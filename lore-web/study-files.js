// Read the learner's selection locally. Return inert text for an editable
// preview. This module never sends, saves or renders the document.
(() => {
  const textTypes = 'txt md markdown rst tex csv tsv json yaml yml toml xml html css sql rs py c h cpp hpp cs java kt go swift js ts jsx tsx rb php sh ps1 lua'.split(' ');
  window.loreStudyAccept = [...textTypes, 'docx', 'pptx'].map(ext => '.' + ext).join(',');
  const MiB = 1024 * 1024;
  const damaged = 'This document could not be read. Save an unencrypted copy or paste the text.';
  const oversized = 'This document is too complex to preview. Export a shorter section or paste the text.';
  function check(condition, message = damaged) {
    if (!condition) throw new Error(message);
  }

  function decode(bytes) {
    const bom = bytes[0] * 256 + bytes[1];
    const encoding = bom === 0xfffe ? 'utf-16le' : bom === 0xfeff ? 'utf-16be' : 'utf-8';
    try {
      return new TextDecoder(encoding, {fatal:true}).decode(bytes);
    } catch {
      throw new Error('This file is binary or uses an unsupported encoding. Save it as UTF-8 text.');
    }
  }

  // Read only the few named OOXML parts needed for body text. The archive is
  // never unpacked to disk. Ignore embedded files, scripts, links and media.
  function indexParts(bytes) {
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
    const u16 = at => view.getUint16(at, true);
    const u32 = at => view.getUint32(at, true);
    let end = bytes.length - 22;
    const first = Math.max(0, end - 65535);
    while (end >= first && (u32(end) !== 0x06054b50 || end + 22 + u16(end+20) !== bytes.length)) end--;
    check(end >= first && u32(end+4) === 0 && u16(end+8) === u16(end+10));
    const count = u16(end+10);
    let pos = u32(end+16);
    const boundary = pos;
    check(count <= 4096 && pos + u32(end+12) === end, oversized);
    const files = new Map();
    for (let i=0; i<count; i++) {
      check(pos + 46 <= end && u32(pos) === 0x02014b50);
      const length = u16(pos+28);
      const next = pos + 46 + length + u16(pos+30) + u16(pos+32);
      check(next <= end && length <= 1024);
      const name = decode(bytes.subarray(pos+46, pos+46+length));
      if (/^(?:word\/document|ppt\/(?:presentation|slides\/slide\d+))\.xml$|^ppt\/_rels\/presentation\.xml\.rels$/.test(name)) {
        const method = u16(pos+10), offset = u32(pos+42);
        check(!files.has(name) && !(u16(pos+8) & 1) && (method === 0 || method === 8));
        check(offset + 30 <= boundary && u32(offset) === 0x04034b50);
        check(u16(offset+6) === u16(pos+8) && u16(offset+8) === method && u16(offset+26) === length);
        const start = offset + 30 + length + u16(offset+28);
        const stop = start + u32(pos+20);
        check(stop <= boundary && decode(bytes.subarray(offset+30, offset+30+length)) === name);
        files.set(name, {method, size:u32(pos+24), crc:u32(pos+16), data:bytes.subarray(start,stop)});
      }
      pos = next;
    }
    check(pos === end);
    return files;
  }

  async function unpack({method, size, crc, data}) {
    let bytes = data;
    if (method === 8) {
      let inflate;
      try { inflate = new DecompressionStream('deflate-raw'); }
      catch { throw new Error('This browser cannot open compressed Office files. Paste the text instead.'); }
      const reader = new Blob([data]).stream().pipeThrough(inflate).getReader();
      bytes = new Uint8Array(size);
      let pos = 0;
      try {
        for (;;) {
          const {value, done} = await reader.read();
          if (done) break;
          check(pos + value.length <= size);
          bytes.set(value, pos);
          pos += value.length;
        }
        check(pos === size);
      } catch {
        await reader.cancel().catch(() => {});
        throw new Error(damaged);
      }
    }
    check(bytes.length === size);
    // Check the ZIP checksum before presenting a potentially corrupted lesson.
    let sum = -1;
    for (const byte of bytes) {
      sum ^= byte;
      for (let bit = 0; bit < 8; bit++) sum = (sum >>> 1) ^ ((sum & 1) ? 0xedb88320 : 0);
    }
    check((~sum >>> 0) === crc);
    return decode(bytes);
  }

  async function officeText(bytes, type) {
    const files = indexParts(bytes);
    let remaining = 8 * MiB;
    async function read(name, root) {
      const part = files.get(name);
      check(part);
      remaining -= part.size;
      check(remaining >= 0, oversized);
      const xml = await unpack(part);
      check(!/<!DOCTYPE|<!ENTITY|<\?xml-stylesheet/i.test(xml));
      // Bound the tree size as well as the decompressed byte count.
      let marks = 0;
      for (const c of xml) if (c === '<') check(++marks <= 180000, oversized);
      const doc = new DOMParser().parseFromString(xml, 'application/xml');
      check(doc.documentElement.localName === root && !doc.querySelector('parsererror'));
      return doc;
    }
    function body(doc) {
      const parts = [];
      const nodes = doc.createTreeWalker(doc, NodeFilter.SHOW_ELEMENT);
      while (nodes.nextNode()) {
        const el = nodes.currentNode;
        switch (el.localName) {
          case 'p': case 'br': case 'cr': parts.push('\n'); break;
          case 'tab': parts.push('\t'); break;
          case 't': if (!el.childElementCount) parts.push(el.textContent); break;
        }
      }
      return parts.join('').trim();
    }
    if (type === 'docx') return body(await read('word/document.xml','document'));

    // Follow the deck's declared order, including slides reordered after creation.
    // Never open external relationships, notes or slides outside the presentation.
    const deck = await read('ppt/presentation.xml','presentation');
    const rels = await read('ppt/_rels/presentation.xml.rels','Relationships');
    const paths = new Map();
    for (const rel of rels.getElementsByTagNameNS('*','Relationship')) {
      const path = rel.getAttribute('Target') || '';
      if (rel.getAttribute('TargetMode') !== 'External' && /^(?:\/ppt\/)?slides\/slide\d+\.xml$/.test(path)) {
        paths.set(rel.getAttribute('Id'), path.startsWith('/') ? path.slice(1) : 'ppt/' + path);
      }
    }
    const slides = deck.getElementsByTagNameNS('*','sldId');
    check(slides.length <= 200, oversized);
    const output = [];
    for (let i=0; i<slides.length; i++) {
      const id = Array.from(slides[i].attributes).find(a => a.localName === 'id' && a.namespaceURI);
      const slide = await read(paths.get(id?.value),'sld');
      if (/^(?:false|0|off)$/.test(slide.documentElement.getAttribute('show'))) continue;
      const text = body(slide);
      if (text) output.push('Slide ' + (i+1) + '\n' + text);
    }
    return output.join('\n\n');
  }

  window.loreStudyFile = async file => {
    check(file?.size, 'Select a file that contains text.');
    const type = file.name.toLowerCase().match(/\.([a-z0-9]+)$/)?.[1];
    const office = type === 'docx' || type === 'pptx';
    check(type !== 'pdf', 'Copy the text from the PDF or export it to TXT or DOCX first.');
    check(office || textTypes.includes(type), 'Choose a text, code, DOCX or PPTX file.');
    const limit = office ? 12 : 2;
    check(file.size <= limit * MiB, 'Choose a file up to ' + limit + ' MiB or paste a shorter excerpt.');
    const bytes = new Uint8Array(await file.arrayBuffer());
    const raw = office ? await officeText(bytes, type) : decode(bytes);
    check(!/[\x00-\x08\x0b\x0e-\x1f\x7f]/.test(raw) && !raw.startsWith('%PDF-'),
      'This looks like binary data. Save it as text first.');
    const text = raw.replace(/\r\n?/g, '\n').trim();
    check(text, 'No readable text found. For scans and images, paste a transcript.');
    if (text.length <= 30000) return text;
    const notice = '\n\n[Preview shortened. Only this excerpt is included.]';
    return text.slice(0, 30000 - notice.length).replace(/[\ud800-\udbff]$/, '') + notice;
  };
})();
