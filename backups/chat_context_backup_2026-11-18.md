# ZCode Chat Context Backup — 2026-11-18 (turn 2)

**How to use this file:** attach/upload it in a future session so the assistant can
restore full context of this conversation and continue where it left off.
This file was written by the assistant itself as a session snapshot.

---

## User's standing rules (apply to EVERY reply from now on)

1. **English only** for all communication.
2. **Zip backup of generated files** must be placed in `/home/z/my-project/download/` every time files are produced.
3. **Chat-context backup** (this kind of file) must be produced every time as well, downloadable from `/home/z/my-project/download/`.

## Original request (turn 1, 2026-11-18)

> i have a dual camera with a idong100 image processor
> http://www.toltech.cn/en/ProductList.jsp
> is there any known linux driver or other software aviable to use it

## Turn 2 request (2026-11-18)

User supplied the device's actual USB enumeration (runs CachyOS):

```
Bus 001 Device 006: ID 0471:2600 Philips (or NXP)
[197933.344475] usb 1-6: USB disconnect, device number 6
[197937.158036] usb 1-6: new high-speed USB device number 7 using xhci_hcd
[197937.348318] usb 1-6: New USB device found, idVendor=0471, idProduct=2600, bcdDevice= 0.00
[197937.354279] usb 1-6: config 1 interface 0 altsetting 0 bulk endpoint 0x2 has invalid maxpacket 64
[197937.354290] usb 1-6: config 1 interface 0 altsetting 0 bulk endpoint 0x82 has invalid maxpacket 64
[197937.354298] usb 1-6: New USB device strings: Mfr=0, Product=0, SerialNumber=0
```

## Research findings (turn 1, verified 2026-11-18)

- **Vendor:** Toltech = Taishan Sports Technology (泰山体育科技), Shenzhen. Brand: i-dong (爱动).
  Created 2007 (Taishan Sports Industry Group + SIAT CAS investment); operating company
  founded 2008-01-16. Products: home motion-sensing fitness on TV and PC platforms.
- **Product family:** idong Sensor V2.6 (device with built-in idong100 processor; 3-D marker
  tracking, outputs coordinates and trajectories) / idong100 chipset (idong100 + BG0316
  module, in-house by Taishan Online) / idong200 chipset (idong200 + idong201 sensor + lens).
- **Key official statement (CN product page, truncated publicly):** 「基于应用层界面设计，
  爱动感应器可为基于Windows、Linux...」 → vendor names Linux as supported application platform.
- **Verdict turn 1:** NO public Linux driver/SDK/download anywhere (vendor site EN+CN, GitHub,
  EN/CN web, Wayback, kernel/USB ID listings). Linux interface almost certainly exists as a
  private OEM SDK (inference from TV/STB+PC history). Options: A lsusb identification,
  B bilingual SDK request to Toltech, C USBPcap/Wireshark + libusb reverse engineering,
  D UVC cameras + OpenCV/ArUco alternative.

## Enumeration analysis (turn 2 — the new core knowledge)

- **0471 = Philips VID** (NXP after the 2006 spin-off; lsusb prints "Philips (or NXP)").
  **PID 2600 is NOT in usb.ids** (no product name shown) and **no public record exists**
  (confirmed by two dedicated web searches — only coincidental digit matches). Likely a
  borrowed or reference-design default ID; says nothing about actual silicon.
- **Not a pwc-family Philips webcam** (those are 0471:0300–0313, full-speed isochronous).
- **Single vendor-specific interface (expect bInterfaceClass 0xff), two bulk endpoints:
  0x02 OUT (commands, presumed) and 0x82 IN (tracking data, presumed).** No UVC/HID/CDC —
  no standard Linux driver will ever bind. Confirms report Section 4.2 inference
  (host gets marker coordinates, not video).
- **"invalid maxpacket 64" ×2:** HS bulk must declare 512; firmware written for full-speed.
  Kernel logs the violation but accepts the endpoints — device enumerated fine. Not an obstacle.
- **Empty strings + bcdDevice 0.00:** reference-firmware quality.
- **Consequences:** Option A complete (final: vendor-specific bulk). Option B stronger —
  tell Toltech "enumerates as 0471:2600, single vendor-specific bulk interface, endpoints
  0x02/0x82". Option C very tractable (2 endpoints, likely small fixed-size records).
- **Safety rule given to user:** reading EP 0x82 is safe; NEVER write to 0x02 speculatively
  (possible firmware-update commands).

## Sources opened (turn 1 — do not re-verify)

1. http://www.toltech.cn/en/ProductList.jsp — product family (fetched OK)
2. http://www.toltech.cn/cn/ProductList.jsp — CN text incl. Windows/Linux sentence (fetched OK)
3. http://www.toltech.cn/en/ProductView.jsp?id=42 — idong100 chipset EN detail page (returned EMPTY)
4. https://wapbaike.baidu.com/subview/2756767/2756767.htm — i-dong brand background (via search excerpt)

Turn 2 added only negative search results for "0471:2600" (no new sources).

## Failed attempts (do NOT redo)

- Wayback fetches of ProductList.jsp (2020 EN, 2023 CN) — timeouts. CN homepage — Error 408.
- EN ProductView.jsp?id=42 and ?id=38 — empty/dynamic; site uses ?id=NN nav; Download (id=22)
  and Development Tool (id=18/19) pages render as nav frames with no files listed.
- Web searches all negative: toltech/idong100/BG0316/github/xeyez/爱动 驱动 SDK 拆解 逆向/
  泰山在线 二次开发/idong200 linux/"0471:2600" (twice, incl. "linux OR driver OR webcam").

## Deliverables (all in /home/z/my-project/download/)

Turn 1: report docx+pdf, backup, zip.
Turn 2 (current state):

- `idong100_Linux_Driver_Report.docx` — now 16 pages, 25 headings, 12 tables, includes
  **Appendix A: USB Enumeration on CachyOS** (raw log box, Table 7 field-by-field decode,
  Table 8 endpoints, A.2 identifiers analysis, A.3 descriptor warnings, A.4 consequences,
  A.5 CachyOS next steps with commands box + udev rule).
- `idong100_Linux_Driver_Report.pdf` — PDF conversion, 16 pages.
- `idong_probe.py` — read-only libusb probe for the user's CachyOS machine (claims interface 0,
  reads EP 0x82, prints hex; prints udev rule on permission error; never writes). Syntax-checked.
- `chat_context_backup_2026-11-18.md` — this file.
- `idong100_research_2026-11-18.zip` — zip backup of all four files above.

Generation scripts (editable — modify these, then re-run the pipeline):
`/home/z/my-project/scripts/idong100_report.js` (docx-js),
`patch_docx_footers.py` (pgNumType cleanup + ROMAN/arabic footers + TOC single-spacing patch —
the TOC patch matters: without it the 25-entry TOC + hint overflows to a nearly blank page),
`verify_report_render.py` (per-page ink + text checks), `check_docx_structure.py`.
Pipeline from /home/z/my-project: `node scripts/idong100_report.js && python3
skills/docx/scripts/add_toc_placeholders.py download/idong100_Linux_Driver_Report.docx --auto
&& python3 scripts/patch_docx_footers.py download/idong100_Linux_Driver_Report.docx && python3
skills/docx/scripts/postcheck.py download/idong100_Linux_Driver_Report.docx` then soffice
convert + verify scripts. Verified: postcheck 9/9, 16 pages, no blank pages, no residues.

## Status / likely next turns

- Awaiting the user's reaction; likely next: they run `sudo python3 idong_probe.py 20` on
  CachyOS and paste the output (hex dump → analyze record structure, or timeouts → start
  command needed); they share `lsusb -v` bInterfaceClass confirmation; they contact Toltech
  and forward the reply; or they bring a USBPcap capture from Windows.
- If they share hex data: look for repeating fixed-size records, little-endian int16/int32
  coordinate triplets, frame counters, or ASCII framing; correlate with marker movement
  (user can wave one marker and watch which bytes change).
- Environment note: this sandbox's model cannot view rendered page images; document checks
  are done programmatically (verify_report_render.py). Keep doing that.
