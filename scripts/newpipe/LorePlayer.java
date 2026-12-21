// SPDX-License-Identifier: GPL-3.0-or-later
import java.net.*;
import java.net.http.*;
import java.io.*;
import java.time.Duration;
import java.util.*;
import org.schabi.newpipe.extractor.NewPipe;
import org.schabi.newpipe.extractor.downloader.*;
import org.schabi.newpipe.extractor.stream.*;
import com.sun.net.httpserver.HttpServer;
import com.sun.net.httpserver.HttpExchange;

public final class LorePlayer extends Downloader {
    static final HttpClient client = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(8))
        .followRedirects(HttpClient.Redirect.NORMAL).build();

    public Response execute(Request request) throws IOException {
        var builder = HttpRequest.newBuilder(URI.create(request.url())).timeout(Duration.ofSeconds(18));
        request.headers().forEach((name, values) -> {
            if (!Set.of("host","content-length","connection","accept-encoding").contains(name.toLowerCase(Locale.ROOT)))
                values.forEach(v -> builder.header(name,v));
        });
        if (request.headers().keySet().stream().noneMatch(k -> k.equalsIgnoreCase("user-agent")))
            builder.header("User-Agent","Mozilla/5.0 (X11; Linux x86_64; rv:135.0) Gecko/20100101 Firefox/135.0");
        var data = request.dataToSend();
        builder.method(request.httpMethod(), data==null ? HttpRequest.BodyPublishers.noBody() : HttpRequest.BodyPublishers.ofByteArray(data));
        try {
            var r=client.send(builder.build(),HttpResponse.BodyHandlers.ofString());
            return new Response(r.statusCode(),"",r.headers().map(),r.body(),r.uri().toString());
        } catch (InterruptedException e) { Thread.currentThread().interrupt(); throw new IOException(e); }
    }
    record Track(URI url, String codec, int bandwidth, int start, int end, int init, long size) {
        String xml(String type) {
            return "<AdaptationSet mimeType=\""+type+"/mp4\"><Representation id=\""+type+
                "\" bandwidth=\""+bandwidth+"\" codecs=\""+codec+"\"><BaseURL>"+type+
                ".mp4</BaseURL><SegmentBase indexRange=\""+start+"-"+end+
                "\"><Initialization range=\"0-"+init+"\"/></SegmentBase></Representation></AdaptationSet>";
        }
    }
    record Clip(Track video,Track audio,long duration,long expires) {
        String manifest(){
            return "<?xml version=\"1.0\"?><MPD xmlns=\"urn:mpeg:dash:schema:mpd:2011\" type=\"static\" "+
                "profiles=\"urn:mpeg:dash:profile:isoff-on-demand:2011\" mediaPresentationDuration=\"PT"+duration+
                "S\" minBufferTime=\"PT2S\"><Period start=\"PT0S\">"+video.xml("video")+audio.xml("audio")+"</Period></MPD>";
        }
    }
    static Track track(Stream s, org.schabi.newpipe.extractor.services.youtube.ItagItem tag) throws IOException {
        URI url=URI.create(s.getContent());
        if (!"https".equals(url.getScheme()) || url.getHost()==null || !url.getHost().endsWith(".googlevideo.com")
           || url.getUserInfo()!=null || url.getPort()!=-1 || !tag.getCodec().matches("[A-Za-z0-9.]+")
           || tag.getIndexEnd()<=tag.getIndexStart()) throw new IOException("Invalid track");
        return new Track(url,tag.getCodec(),tag.getBitrate(),tag.getIndexStart(),tag.getIndexEnd(),tag.getInitEnd(),tag.getContentLength());
    }
    static final Map<String,Clip> cache=new LinkedHashMap<>();
    static synchronized Clip resolve(String id) throws Exception {
        Clip hit=cache.get(id);
        if(hit!=null && hit.expires>System.currentTimeMillis()) return hit;
        var info=StreamInfo.getInfo("https://www.youtube.com/watch?v="+id);
        var video=info.getVideoOnlyStreams().stream().filter(v->v.isUrl() && v.getCodec()!=null && v.getCodec().startsWith("avc1"))
            .min(Comparator.comparingInt(v->Math.abs(v.getItagItem().getHeight()-720))).orElseThrow();
        var audio=info.getAudioStreams().stream().filter(a->a.isUrl() && a.getCodec()!=null && a.getCodec().startsWith("mp4a"))
            .min(Comparator.comparingInt(a->(a.getAudioTrackType()==AudioTrackType.ORIGINAL?0:10000)+Math.abs(a.getAverageBitrate()-128))).orElseThrow();
        var clip=new Clip(track(video,video.getItagItem()),track(audio,audio.getItagItem()),info.getDuration(),System.currentTimeMillis()+3600000);
        if(cache.size()>=24)cache.remove(cache.keySet().iterator().next());
        cache.put(id,clip);
        return clip;
    }
    static final HttpClient media=HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(8)).build();
    static void handle(HttpExchange x) throws Exception {
        String path=x.getRequestURI().getPath();
        if(!"GET".equals(x.getRequestMethod()) || !path.matches("/[a-zA-Z0-9_-]{11}/(clip[.]mpd|(audio|video)[.]mp4)")){
            x.sendResponseHeaders(404,-1);return;
        }
        var c=resolve(path.substring(1,12));
        var h=x.getResponseHeaders();
        if(path.endsWith(".mpd")){
            byte[] data=c.manifest().getBytes(java.nio.charset.StandardCharsets.UTF_8);
            h.set("Content-Type","application/dash+xml");
            x.sendResponseHeaders(200,data.length);
            x.getResponseBody().write(data);
            return;
        }
        boolean video=path.endsWith("video.mp4");
        var t=video?c.video:c.audio;
        var range=x.getRequestHeaders().getFirst("Range");
        if(range==null || !range.matches("bytes=[0-9]{1,14}-[0-9]{1,14}")){x.sendResponseHeaders(416,-1);return;}
        var bounds=range.substring(6).split("-");
        long length=Long.parseLong(bounds[1])-Long.parseLong(bounds[0])+1;
        if(length<=0 || length>8388608){x.sendResponseHeaders(416,-1);return;}
        var r=media.send(HttpRequest.newBuilder(t.url).timeout(Duration.ofSeconds(25)).header("Range",range).build(),
            HttpResponse.BodyHandlers.ofInputStream());
        try(var body=r.body()){
            if(r.statusCode()!=206){x.sendResponseHeaders(502,-1);return;}
            h.set("Content-Range",r.headers().firstValue("Content-Range").orElseThrow());
            h.set("Accept-Ranges","bytes");
            h.set("Content-Type",video?"video/mp4":"audio/mp4");
            x.sendResponseHeaders(206,length);
            body.transferTo(x.getResponseBody());
        }
    }
    public static void main(String[] args) throws Exception {
        NewPipe.init(new LorePlayer());
        var server=HttpServer.create(new InetSocketAddress("127.0.0.1",18880),12);
        server.setExecutor(java.util.concurrent.Executors.newFixedThreadPool(6));
        server.createContext("/",x->{
            try {handle(x);}
            catch(Exception e){
                System.err.println(e.getClass().getSimpleName());
                if(x.getResponseCode()<0)x.sendResponseHeaders(502,-1);
            } finally {x.close();}
        });
        server.start();
    }
}
