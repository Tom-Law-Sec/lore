import {test, expect, type Page} from '@playwright/test';
import {crc32, deflateRawSync} from 'node:zlib';

// Build tiny OOXML fixtures with the standard ZIP directory. No real study
// material, external service, archive library or on-disk fixture is needed.
function office(parts: Record<string,string>, compress = true) {
  const entries: Buffer[] = [], headers: Buffer[] = [];
  let offset = 0;
  for (const [path, text] of Object.entries(parts)) {
    const name = Buffer.from(path), raw = Buffer.from(text);
    const bytes = compress ? deflateRawSync(raw) : raw;
    const local = Buffer.alloc(30), central = Buffer.alloc(46);
    local.writeUInt32LE(0x04034b50);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(compress ? 8 : 0, 8);
    local.writeUInt32LE(crc32(raw), 14);
    local.writeUInt32LE(bytes.length, 18);
    local.writeUInt32LE(raw.length, 22);
    local.writeUInt16LE(name.length, 26);
    central.writeUInt32LE(0x02014b50);
    local.copy(central, 6, 4, 30);
    central.writeUInt32LE(offset, 42);
    entries.push(local, name, bytes);
    headers.push(central, name);
    offset += local.length + name.length + bytes.length;
  }
  const end = Buffer.alloc(22), directory = Buffer.concat(headers);
  end.writeUInt32LE(0x06054b50);
  end.writeUInt16LE(headers.length / 2, 8);
  end.writeUInt16LE(headers.length / 2, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...entries, directory, end]);
}

async function preview(page: Page, name: string, input: Buffer|string) {
  return page.evaluate(async ({name,data}) => {
    const bytes = Uint8Array.from(atob(data), c => c.charCodeAt(0));
    try {
      return {text:await (window as any).loreStudyFile(new File([bytes], name))};
    } catch (error) {
      return {error:(error as Error).message};
    }
  }, {name, data:Buffer.from(input).toString('base64')});
}

test.beforeEach(async ({page}) => {
  await page.goto('/gallery');
  await page.waitForSelector('.gallery');
});

test('study preview reads multilingual notes and code, caps output and rejects binary data', async ({page}) => {
  const accept = await page.evaluate(() => (window as any).loreStudyAccept.split(','));
  expect(accept).toEqual(expect.arrayContaining(['.txt','.md','.rs','.csv','.docx','.pptx']));
  expect(await preview(page, 'study.MD', '日本語\r\nПривет')).toEqual({text:'日本語\nПривет'});
  const code = 'fn main() { println!("Hello"); }';
  expect(await preview(page, 'hello.rs', code)).toEqual({text:code});
  const long = (await preview(page, 'notes.txt', 'x'.repeat(31000))).text;
  expect(long.length).toBeLessThanOrEqual(30000);
  expect(long).toContain('Preview shortened');
  expect((await preview(page, 'data.csv', 'x\x00y')).error).toMatch(/binary/);
  expect((await preview(page, 'empty.md', '  ')).error).toMatch(/No readable text/);
  expect((await preview(page, 'notes.pdf', '%PDF-')).error).toMatch(/PDF/);
  expect(await page.evaluate(async () => {
    try { await (window as any).loreStudyFile(new File([new Uint8Array(2*1024*1024+1)],'notes.txt')); }
    catch (error) { return (error as Error).message; }
  })).toContain('2 MiB');
});

test('DOCX preview joins runs, ignores unrelated content and rejects broken or excessive XML', async ({page}) => {
  const path = 'word/document.xml';
  const doc = '<w:document xmlns:w="urn:word"><w:body><w:p><w:r><w:t>Motion &amp; </w:t></w:r>'+
    '<w:r><w:t>力</w:t></w:r></w:p><w:p><w:t>Second</w:t></w:p></w:body></w:document>';
  for (const compress of [true,false]) {
    const zip = office({[path]:doc, 'word/comments.xml':'private note'},compress);
    expect(await preview(page, 'lesson.docx', zip)).toEqual({text:'Motion & 力\nSecond'});
  }
  const broken = office({[path]:doc},false);
  broken[30 + path.length + doc.indexOf('Motion')] ^= 1;
  for (const bad of [broken, Buffer.from('not an archive'), office({[path]:'<!DOCTYPE x>'+doc})]) {
    expect((await preview(page, 'lesson.docx', bad)).error).toMatch(/could not be read/);
  }
  const expansion = office({[path]:'a'.repeat(8*1024*1024+1)});
  expect((await preview(page, 'lesson.docx', expansion)).error).toMatch(/too complex/);
});

test('PPTX preview respects deck order and excludes hidden slides, notes and external resources', async ({page}) => {
  const names = [3,1,2];
  const deck = '<p:presentation xmlns:p="urn:p" xmlns:r="urn:r"><p:sldIdLst>'+
    names.map(n=>'<p:sldId id="'+(256+n)+'" r:id="r'+n+'"/>').join('')+'</p:sldIdLst></p:presentation>';
  const rels = '<Relationships>'+names.map(n=>'<Relationship Id="r'+n+'" Target="slides/slide'+n+'.xml"/>').join('')+
    '<Relationship Id="external" TargetMode="External" Target="https://invalid.example/"/></Relationships>';
  const slide = (n:number) => '<sld show="'+(n===2?0:1)+'"><p><t>Text '+n+'</t></p></sld>';
  const zip = office({'ppt/presentation.xml':deck, 'ppt/_rels/presentation.xml.rels':rels,
    'ppt/slides/slide1.xml':slide(1), 'ppt/slides/slide2.xml':slide(2), 'ppt/slides/slide3.xml':slide(3),
    'ppt/notesSlides/notesSlide1.xml':slide(4)});
  const requests: string[] = [];
  await page.route('https://invalid.example/**', route => {
    requests.push(route.request().url());
    return route.abort();
  });
  expect(await preview(page,'revision.pptx',zip)).toEqual({text:'Slide 1\nText 3\n\nSlide 2\nText 1'});
  expect(requests).toEqual([]);
});
