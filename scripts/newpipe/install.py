from pathlib import Path
import urllib.request as web
import xml.etree.ElementTree as ET
import concurrent.futures
base='https://jitpack.io/com/github/TeamNewPipe/NewPipeExtractor/v0.27.2/NewPipeExtractor-v0.27.2'
root=ET.fromstring(web.urlopen(base+'.pom').read())
def get(url):
    file=Path('lib',url.split('/')[-1]+'.jar')
    if not file.exists():
        data=web.urlopen(url+'.jar',timeout=40).read()
        assert data[:2]==b'PK'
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
