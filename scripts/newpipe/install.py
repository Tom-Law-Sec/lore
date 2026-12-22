from pathlib import Path
import hashlib
import urllib.request as web
import xml.etree.ElementTree as ET
import concurrent.futures
# These jars run as your user. Recompute the list when you change the version.
SHA256={
    'NewPipeExtractor-v0.27.2.jar':
        '5550a096003a43b8030fd08a7f3fe7e29c4e6a70e9ae857e4984f61a7b730e3f',
    'jsoup-1.24.1.jar':
        'fabbb4aaf7fb5340aed0613826ecd110427999d765d8e0367cedde2950d7097c',
    'jsr305-3.0.2.jar':
        '766ad2a0783f2687962c8ad74ceecc38a28b9f72a2d085ee438b7813e928d0c7',
    'kotlin-stdlib-2.5.0.jar':
        '6163cdd7e635d01bf9f0329f9b4e7f67bb46454497c235e82d129fee470183a7',
    'nanojson-e9d656ddb49a412a5a0a5d5ef20ca7ef09549996.jar':
        'd495881a322b3c72e5d43284afd7d7021520028ca8b7c6ba861e3fd8d90614d5',
    'protobuf-javalite-4.37.0.jar':
        '6f3b270f8d5ce252328c62d103f180bb3f8ca02528652288e4536fc059f890f8',
    'rhino-1.8.1.jar':
        '98a06d42bdd69da15bf9c2a7812b4cfe648ca9e64fe8baaeb502a32b0ed2c8ac',
    'rhino-engine-1.8.1.jar':
        'ff38ad60aa32a23942f60242a433a2583a5407841745510754a43e0e61dd95cf',
}
base='https://jitpack.io/com/github/TeamNewPipe/NewPipeExtractor/v0.27.2/NewPipeExtractor-v0.27.2'
root=ET.fromstring(web.urlopen(base+'.pom').read())
def get(url):
    file=Path('lib',url.split('/')[-1]+'.jar')
    data=file.read_bytes() if file.exists() else web.urlopen(url+'.jar',timeout=40).read()
    if hashlib.sha256(data).hexdigest()!=SHA256.get(file.name):
        raise SystemExit(f'Checksum mismatch or unknown file: {file.name}')
    if not file.exists():
        file.write_bytes(data)
    print(file.name,file.stat().st_size)
urls=[base]
for dep in root.findall('.//{*}dependency'):
    g,a,v=[dep.find('{*}'+k).text for k in ['groupId','artifactId','version']]
    repo='https://jitpack.io' if g.startswith('com.github.') else 'https://repo.maven.apache.org/maven2'
    urls.append(f"{repo}/{g.replace('.', '/')}/{a}/{v}/{a}-{v}")
Path('lib').mkdir(exist_ok=True)
with concurrent.futures.ThreadPoolExecutor(5) as pool:
    list(pool.map(get,urls))
