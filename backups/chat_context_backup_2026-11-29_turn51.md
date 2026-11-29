# Chat context backup - turn 51 - 2026-11-29

Project: idong100 (Toltech / i-dong "idong Sensor V2.6.0.6", USB 0471:2600
boot -> 0471:2500 running). Repo:
https://github.com/thomas7475/Idong100.git (main b898e3e at turn 51
start = the turn-50 state). The T15 bench command and the GitHub
WRITE-permission blocker are at the bottom - read those two first.

## User message of turn 51

The T14 bench output: `cargo run --features usb --example records --
--cmos --frames 10` - steps [1/7]-[3/7] PASS (enumerate/identity/
session init + poll cycle 6/6), [4/7] FPGA bring-up FAIL: `fpga
download failed (vendor -10015: FPGA_DOWNLOAD_START reply 0 B (need
8; empty = the device stayed silent))`. Upload: video_run14.zip (3
real frames of 614,400 B + chA/chB PNGs, the video plane ground
truth). Standing rules: English only; zips + chat backup in
download/ every turn; PAT never printed or stored; pure cmd .bat, no
PowerShell; never full cargo builds (use -j 2).

## What turn 51 found - the headline

**THE UNIT IS 2nd-GENERATION HARDWARE AND THE VENDOR NEVER SENDS THE
BITSTREAM TO IT.** The T14 silence is CORRECT device behaviour, not a
frame bug.

1. THE PLATFORM DETECT (xeyezHal.dll): every exported entry runs
   0x17090 -> 0x16dd0, which asks UsbPlugDetect.dll for the plug-in
   buffer and matches `vid_0471&pid_XXXX`: 2500 -> 5, 2600 -> 4,
   2100 -> 3, 0668 -> 2, 0666 -> 1. The getter 0x17010 maps 1..3 =
   GENERATION 1, >= 4 = GENERATION 2. This unit (2500/2600) = Gen 2.
2. THE DISPATCH: Gen 1 = the open machine 0x13b70 (flash check, THE
   BITSTREAM DOWNLOAD, ChipIDVerify, CMOS/FPGA/LED tables); Gen 2 =
   the flow 0xaea0 with `xeyezHal_DownLoadFpga` = a NO-OP returning
   success (mov eax,1; ret @0x14bdd). The FPGA is configured from an
   on-board PROM - video streams with no host download (run 14
   analyzed: 3 frames, chA sd 59 real image, chB 129.0 +- 4.3 flat).
3. THE WIRE PROOF: turn-50's "run1 has zero bulk-out" re-check was an
   artifact - pcap50_scan.py treated xfer==1 as bulk, but USBPcap is
   ISO=0, INTR=1, CTRL=2, **BULK=3**. Re-decoded cap7 holds THREE
   complete vendor connect cycles (t=46/216/257) with ZERO bitstream
   bytes and zero EP 0x83 traffic.
4. THE GEN-2 WIRE FLOW (cap7, byte-pinned): 0x0008 version -> [if
   bootloader "2600": the flash 0x0101/blocks/0x0201/0x0301/0x0401 +
   the 0x000D state-wait until 5] -> per CMOS sensor (index byte 2
   then 3 at frame +4): 0x0004 CMOS_CFG_START (slow ~1.2 s ack) ->
   0x0104 56 B + 0x0104 24 B -> 0x0204 readbacks -> 0x0404 END ->
   0x0003 FPGA_CFG_START -> 0x0103 x6 (46 B register table) -> 0x0203
   readbacks -> 0x0303 END -> 0x0005 GET_CAL_INFO_START -> 0x0008.
   Steady state: 0x000D + 0x040F pairs ~1.4 s, 0x0005 every ~10 s.
5. **THE GEN-2 RECORD PATH**: 0x0205 - our "stream poll" - is
   GetBlobData (p2 impls @0x7c00-0x8500, 64-B records, the vendor
   data thread reads it at USBComFPS = 35), opened by 0x0005
   GET_CAL_INFO_START (GetBlobBegin @0x8870 = the _InitBlobUpload
   step of turn 33). The turn-35 ThirdLens capture holds 2,963 with
   live records. T12 VERDICT B / T13 state-1 silence / T14 START
   silence all explained: the ENS + PU/OD EP 0x83 plane is Gen-1
   only, and 0x0002 is not implemented by the 2619 firmware.
6. Table files extracted from xeyez_Lobby.dat (7zz NSIS):
   30fps_1/30fps_Global_0316_Cmos.txt == CMOS_TABLE_56+24,
   30fps_1/30fps_Global_blob_1LED.dat == CMOS_REG8_CHUNKS (both
   byte-identical); the old 30fps/ blob table differs at byte 34.
   xEyeUsb.ini DevicePlatform/SimPlatform are dead config (no engine
   DLL reads them - the real source is the PID detect).
7. THE GEN-1 DONE FRAME CORRECTED: pushes at 0x10130 bottom-up give
   a=2,b=1,c=FLAGS 1,d=0,word 0 -> `7f 55 02 01 01 00 00 00` (the
   turn-50 table had the 1 in the trailing word).

## The implementation (committed locally as 5254432, NOT pushed)

- protocol::Platform {Gen1,Gen2} + from_pid; the bench prints the
  decode and gates the Gen-1-only paths.
- init_cmos rewritten: the full vendor register phase (both sensors,
  framed, all writes then all readbacks - 26 writes).
- blob_begin / poll_stream_raw (RuntimeSession + Session::wrap);
  command constants renamed to vendor semantics (CMD_CMOS_CFG_START/
  END, CMD_FPGA_CFG_START, CMD_BLOB_BEGIN/DATA, CMD_STATE_QUERY,
  CMD_LED_040F).
- fpga_step_frame(cmd, flags, word) + the corrected DONE frame; the
  download documented Gen-1-only.
- records.rs = the T15 platform-aware bench: [4/7] skips the
  bitstream on Gen-2 (--fpga forces, --fpga-only), [5/7] 0x0005 +
  0x0205 blob reads @35 ms with raw dumps, --ens keeps the Gen-1
  plane, --no-ldr/--no-match as before.
- Docs: PROTOCOL (Hardware platforms + Gen-2 blob records sections,
  turn-50 section corrected), LINUX_TESTS (T14 result + T15 matrix),
  DRIVER_STATUS (turn-51 entry + rows + missing list), README,
  firmware/README.
- 170 tests green BOTH feature states (+4), nightly fmt clean,
  examples warning-free. Research: agents/23-turn51/FINDINGS.md +
  10 artifacts + 4 scripts. Deliverable zip: download/idong100_turn51.zip.

## THE BLOCKER: GitHub write permission

The GitHub plugin (MCP) can READ the repo but the branch create got
`403 Resource not accessible by integration` - the GitHub App behind
the plugin is not authorized for WRITE on this repository. The user
must either (a) GitHub -> Settings -> Applications -> find the app
this plugin uses -> add Idong100 to its repository access, or (b)
send a fresh PAT like in earlier turns (never printed/stored). The
turn-51 commit sits locally in /home/z/my-project/idong-repo
(5254432 on top of b898e3e) and is ready to push the moment either
path is open.

## NEXT BENCH (T15)

```
cargo run --features usb --example records -- --cmos --frames 10
```
- records answering code 04 (NEW frames) = the Gen-2 marker plane is
  LIVE; the blob payload layout is the next decode (pair the dumps
  with classifying.dll's input model).
- records answering but all code 00 = T16: the A/B with a video
  session running at the same time.
- 0x0005 itself silent = rerun on a fresh landing; if persistent the
  StereoCameraBridge/classifier gates are the next decode target.
- --ens keeps the Gen-1 ENS plane, --fpga forces the bitstream.

## Open threads (unchanged unless noted)

- Folder structure: DONE (all code under software/src/ since turn 39)
  - verified again this turn.
- Calibration off-by-one: FIXED earlier (payload vs wire-record
  parser); run 14's identity step parses |T| 100.0 mm fx 432.3 px.
- V4L2 sensor port matching: fixed in earlier turns (runs 7-14
  stream); video plane fully working.
- 8051 firmware upload: done (T8 PASS x2, FLASH_CONFIRMED since turn
  42); the Gen-2 open flow this turn re-confirmed the vendor flashes
  on every bootloader landing (0x6cc0 DownLoadHex in StartFlow @0xaea0).
- P4 ROS 2 rclrs glue: still pending a ROS 2 install.
