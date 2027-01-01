// CI regression check for the normal x64 executable. This checks static
// imports and known diagnostics markers. It cannot prove runtime behavior.
import { readFileSync } from 'node:fs';

const exe = readFileSync(process.argv[2] ?? 'target/release/keyboom-desktop.exe');
const u16 = offset => exe.readUInt16LE(offset);
const u32 = offset => exe.readUInt32LE(offset);
const pe = u32(0x3c);
const optional = pe + 24;
if (u16(0) !== 0x5a4d || u32(pe) !== 0x4550 || u16(optional) !== 0x20b) {
  throw Error('Expected a Windows PE32+ executable');
}
const sections = Array.from({ length: u16(pe + 6) }, (_, i) => {
  const section = optional + u16(pe + 20) + 40 * i;
  return { address: u32(section + 12), size: u32(section + 16), offset: u32(section + 20) };
});
function resolve(rva) {
  const s = sections.find(s => rva >= s.address && rva - s.address < s.size);
  if (!s) throw Error('Unmapped PE address');
  return rva - s.address + s.offset;
}
function ascii(address) {
  const end = exe.indexOf(0, address);
  if (end < 0 || end - address > 1024) throw Error('Bad import name');
  return exe.toString('ascii', address, end);
}

const imports = new Set();
const libraries = new Set();
for (const [id, size, name, table, fallback] of [[1, 20, 12, 0, 16], [13, 32, 4, 16, 12]]) {
  const dir = optional + 112 + id * 8;
  if (u32(optional + 108) <= id || !u32(dir)) continue;
  const first = resolve(u32(dir));
  for (let entry = first; entry < first + u32(dir + 4) && u32(entry + name); entry += size) {
    const dll = ascii(resolve(u32(entry + name))).toLowerCase();
    libraries.add(dll);
    for (let p = resolve(u32(entry + table) || u32(entry + fallback)); exe.readBigUInt64LE(p); p += 8) {
      if (exe[p + 7] & 0x80) continue;
      imports.add(ascii(resolve(u32(p)) + 2));
    }
  }
}
if (!imports.has('RegisterHotKey') || !imports.has('RegisterRawInputDevices') || !imports.has('TranslateAcceleratorW')) {
  throw Error('Expected the desktop binary with panel shortcuts and opt-in keyboard activity');
}
const bad = [];
for (const name of imports) {
  if (/^(?:GetRawInput(?:Buffer|Data|DeviceInfo|DeviceList)|SetWindowsHookEx|SetWinEventHook|GetGUIThreadInfo|ReadProcessMemory|GetAsyncKeyState|GetKeyState|GetKeyboardState|TranslateMessage|ToAscii|ToUnicode|GetClipboardData|OpenClipboard|GetWindowText|GetKeyNameText|WSAStartup|socket|connect|sendto|InternetOpen|WinHttpOpen|URLDownloadToFile)/i.test(name)) {
    bad.push(name);
  }
}
for (const name of libraries) {
  if (/^(?:uiautomationcore|wininet|winhttp|urlmon|wsock32|ws2_32|dnsapi)\.dll$/i.test(name)) bad.push(name);
}
for (const marker of ['--lab-child', '--peak-bench', '--peak-soak', '--music-quick', '--music-bench', '--field-bench', '--global-load', 'measurements/', 'idle_s,idle_cpu_ms']) {
  if (exe.includes(marker) || exe.includes(Buffer.from(marker, 'utf16le'))) bad.push(marker);
}
if (bad.length) throw Error('Review desktop privacy changes: ' + bad.join(', '));
console.log('Desktop static checks passed for ' + libraries.size + ' libraries and ' + imports.size + ' imports.');
