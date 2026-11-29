# ZCode Chat Context Backup — 2026-11-23 (turn 3)

**How to use this file:** attach/upload it in a future session so the assistant can
restore full context of this conversation and continue where it left off.
This file was written by the assistant itself as a session snapshot.

---

## User's standing rules (apply to EVERY reply from now on)

1. **English only** for all communication.
2. **Zip backup of generated files** must be placed in `/home/z/my-project/download/` every time files are produced.
3. **Chat-context backup** (this kind of file) must be produced every time as well, downloadable from `/home/z/my-project/download/`.
4. **NEVER run full `cargo` builds** for the complete project — the sandbox/machine does not have enough RAM. If Rust work happens later: use `cargo check`, build single bins/examples incrementally, or lower parallelism; never a full project build.

## Original request (turn 1, 2026-11-18)

> i have a dual camera with a idong100 image processor
> http://www.toltech.cn/en/ProductList.jsp
> is there any known linux driver or other software aviable to use it

## Turn 2 (2026-11-18): USB enumeration supplied (CachyOS)

- Enumerates as **0471:2600** ("Philips (or NXP)"; PID not in usb.ids), high-speed,
  single vendor-specific interface, bulk endpoints **0x02 OUT / 0x82 IN**, maxpacket 64
  (HS violation logged but accepted), no string descriptors, bcdDevice 0.00, no driver binds.
- Deliverables then: main report docx+pdf (16 pp, incl. Appendix A), idong_probe.py,
  backup md, zip. (Those files exist only as user uploads now — see environment note.)

## Turn 3 (2026-11-23, this turn): T24C16A EEPROM dump supplied and fully analysed

User: "the board with the idong100 has a t24c16a eeprom i made a dump analyze it maybe it
helps to get information." Files: `24c16-dump.bin` and `24c16-dump.hex.bin` (byte-identical,
MD5 `dc02fce8ca39155135a4b0368b3f33ae`, exactly 2048 B = full chip).

### The complete, verified decode (all checksums MATCH 6/6)

**Record format (reverse-engineered):** `[payload bytes][checksum = sum(payload) & 0xFF][0xFF separator]`.
Every record stored twice; second copy exactly **+0x400** later. Both copies byte-identical.

| Offset | Size | Content |
|---|---|---|
| 0x0000-0x000F | 16 B | Header tag `ef0123456789abcd` (all 16 hex digits, each exactly once) |
| 0x0100-0x016F | 112 B | 28 x float32 LE: stereo calibration (see below) |
| 0x0170-0x0178 | 9 B | 8 zero bytes padding + checksum 0x9E (verified) |
| 0x0180-0x0191 | 18 B | `"2059"` + 12 zero bytes + checksum 0xD0 (verified) |
| 0x0192-0x01A3 | 18 B | 8 x int16 LE `[386, 473, 215, 303, 142, 221, 0, 0]` + checksum 0xCF (verified) |
| 0x0300-0x0321 | 34 B | Serial `AB460DC8BA12C6840B49CD5786C329DD` (128-bit) + checksum 0x50 (verified) |
| 0x0322-0x0327 | 6 B | `"000T"` + checksum 0xE4 (verified) — production/firmware tag, meaning unknown |
| 0x0328-0x032C | 5 B | `"2613"` + checksum 0xCC (verified) — batch/date code, meaning unknown |
| 0x0500 / 0x0700 | — | Exact duplicates of the 0x0100 / 0x0300 records (verified byte-identical) |
| rest | 1.6 KB | All 0xFF. 80.0% of chip unprogrammed |

**Stereo calibration floats (OpenCV convention, offsets 0x0100+4*i):**

- Camera 1: fx=428.761292, fy=430.208038, cx=312.787292, cy=212.867691
- Camera 1 distortion: k1=0.042773, k2=-0.070018, p1=-0.000007, p2=-0.000250
- Camera 2: fx=435.891205, fy=437.767944, cx=312.149200, cy=179.222244
- Camera 2 distortion: k1=0.024833, k2=-0.044414, p1=0.000232, p2=-0.000101
- R (row-major): [0.999981, 0.002477, -0.005639; -0.002544, 0.999927, -0.011812; 0.005609, 0.011827, 0.999914]
  — orthonormal, det=1.000000; angles rx +0.677 deg, ry -0.323 deg, rz -0.142 deg
- T = (99.5627, 0.4639, 9.3304) mm — **|T| = 100.0000 mm exactly** (designed baseline; proves decode)

**Derived geometry:** fx_mean=432.3262 px; principal-point delta dx=-0.64 px, dy=-33.65 px;
h-FOV 58.1/73.0/79.6 deg for 480/640/720 px width; v-FOV 45.2/58.1 deg for 360/480 px height;
cx≈313 in both cameras → likely 640-px-wide frame (height not decidable from dump).
Depth uncertainty sigmaZ = Z^2*sigma_u/(fx*B): 0.2/0.5/1.0 px → 4.6/11.6/23.1 mm at 1 m,
18.5/46.3/92.5 mm at 2 m, 41.6/104.1/208.2 mm at 3 m.

**NOT in the EEPROM (searched, negative):** USB descriptors (12 01 / 09 02 / 09 04 / 07 05 / 04 03),
VID 0471 / PID 2600 bytes, vendor/product strings (ASCII or UTF-16LE), firmware code, protocol bytes.

### Consequences (agreed with user's project goals)

1. Hardware proof of onboard stereo processing → host receives processed coordinates (confirms main report §4.2 inference).
2. Geometry known → any captured bulk stream can be validated by reprojection (fx≈432 px, 100 mm baseline).
3. Serial `AB460DC8BA12C6840B49CD5786C329DD` → add to the Toltech SDK request email.
4. New Option C accelerator: protocol lives in **main firmware flash** (internal or SPI NOR); read-only flash dump is the next best evidence source (never write).
5. **Never write to the EEPROM**; dump + verified format = byte-exact restoration capability; MD5 is the reference.

## Deliverables this turn (all in /home/z/my-project/download/)

- `idong100_EEPROM_Analysis.docx` — 14 pages: cover (R1 recipe, DM-1 palette), TOC (roman
  front matter, 18 entries), 8 sections + Appendices A/B, 14 tables. postcheck 9/9.
- `idong100_EEPROM_Analysis.pdf` — LibreOffice conversion, 14 pages, render-checked page by page.
- `idong100_eeprom_annotated_hexdump.txt` — full 2048-byte annotated hexdump (all regions + FF notes).
- `eeprom_analyze.py` — dump mapping/strings/entropy/pattern tool (copy of scripts/).
- `eeprom_decode.py` — full decode + checksum + geometry verification (copy of scripts/).
- `chat_context_backup_2026-11-23.md` — this file.
- `idong100_research_2026-11-23.zip` — zip backup of all of the above.

## Generation pipeline (rebuild if scripts/ is wiped again)

Environment: sandbox was recycled between turn 2 and turn 3 — old scripts/ and download/
contents were gone; everything was rebuilt. docx npm package: installed via
`npm install docx` from /home/z/my-project (resolves at /home/z/node_modules; loads fine).

```
node scripts/eeprom_report.js                      # docx-js, computes all numbers from the dump
python3 skills/docx/scripts/add_toc_placeholders.py download/idong100_EEPROM_Analysis.docx --auto
python3 scripts/fix_toc_ghost.py download/idong100_EEPROM_Analysis.docx   # removes duplicated 1st TOC entry inside field-begin para
python3 scripts/patch_footers.py download/idong100_EEPROM_Analysis.docx   # strips empty pgNumType, adds \* ROMAN / \* arabic
python3 skills/docx/scripts/postcheck.py download/idong100_EEPROM_Analysis.docx   # must pass 9/9
soffice --headless --convert-to pdf ... ; pdftoppm -r 60 ... ; view /tmp/render/page-NN.jpg
python3 scripts/make_hexdump_txt.py                # annotated hexdump txt
```

Gotchas learned this turn (do not relearn):
- add_toc_placeholders leaves a ghost duplicate of entry 1 inside the TOC field-begin
  paragraph (empty PAGEREF, no page number) — fix_toc_ghost.py removes it.
- Appendix hexdump columns: mono font size 13 (6.5 pt) + widths 52/21/27 required;
  at 7.5 pt LibreOffice's substituted mono font wraps the 51-char hex lines.
- docx-js: footer patch must map sectPr pgNumType fmt -> footer file via rels (patch_footers.py does this).
- postcheck flags nothing on this layout; body line 312, table cells 264.

## Prior research state (turn 1-2 summary — still valid, do not re-verify)

- Vendor: Toltech = Taishan Sports Technology (Shenzhen); brand i-dong (est. 2007/2008).
- Product family: idong Sensor V2.6 (device, idong100 + BG0316 module) / idong100 chipset /
  idong200 chipset. CN page states sensor serves Windows AND Linux applications (text truncated publicly).
- NO public Linux driver/SDK anywhere (vendor site, GitHub, web EN/CN, Wayback, usb.ids).
- USB: 0471:2600, vendor-specific bulk, endpoints 0x02/0x82, no class driver possible.
- Failed approaches (do NOT redo): Wayback fetches of toltech pages (timeouts/408), EN ProductView
  pages (empty), web searches for driver/SDK/"0471:2600" (all negative).
- Main report deliverables from turns 1-2 (docx/pdf 16 pp, probe script, old zip) exist as USER UPLOADS;
  the assistant-side copies were lost in the sandbox recycle.

## Status / likely next turns

- Awaiting user's next evidence or reply. Likely paths:
  1. User runs `sudo python3 idong_probe.py 20` on CachyOS → hex dump of EP 0x82
     → validate against fx≈432 px / 100 mm baseline; work out record format.
  2. User identifies main SPI NOR flash chip on the board (label photo / part number) →
     plan a read-only flash dump; look for command bytes for EP 0x02.
  3. User sends the bilingual SDK request (now including serial AB460DC8BA12C6840B49CD5786C329DD)
     and forwards Toltech's reply.
  4. User brings a USBPcap/Wireshark capture from Windows vendor software
     (filter `usb.transfer_type == 3`) → decode command protocol.
- Safety rules in force: read-only on EP 0x82; NEVER write EP 0x02 speculatively;
  NEVER write to the T24C16A EEPROM; no full cargo builds (RAM).
