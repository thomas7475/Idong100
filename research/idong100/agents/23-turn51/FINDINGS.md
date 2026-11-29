# Turn 51 findings: the platform decode - this unit is 2nd-generation hardware

Date: 2026-11-29 (turn 51). Trigger: the T14 bench (user, this turn)
- steps [1/7]-[3/7] PASS (runtime at addr 2, identity + calibration
intact, register phase + poll cycle 6/6), then [4/7] FAIL:

```
FPGA bring-up: download A_a_v4.4_BG0313.bit (StartFlow step 3)
FAIL: USB error: fpga download failed (vendor -10015:
  FPGA_DOWNLOAD_START reply 0 B
  (need 8; empty = the device stayed silent))
```

Uploads: that bench output + `video_run14.zip` (3 real frames,
614,400 B each + chA/chB PNGs, captured 2026-11-27 18:06 - run 14 of
the video example).

## 0. The verdict up front

**The captured unit (0471:2600/2500) is 2nd-GENERATION hardware. The
vendor NEVER downloads the FPGA bitstream to it - the entire
`DownLoadFpga` flow is a generation-1 path, and on generation 2 the
vendor's own dispatch is a no-op that returns success.** The T14
silence is the 2619 firmware correctly ignoring a foreign command.
And the marker records of this unit do not flow on EP 0x83/0x03 at
all: they flow as **64-B `0x0205` blob reads on the session plane**
(EP 0x02/0x82) - the command our driver had been calling "the stream
poll" since turn 35.

## 1. The platform auto-detect (xeyezHal.dll)

Every exported xeyezHal entry point runs the same preamble
(`0x17090`, `0x17010`): if the word at `0x100821f4` is unset it is
filled by **`0x16dd0`** - the PID detect:

```
UsbPlugDetect.dll!USBPlugInGetBuffer() -> 0xA0-B plug-in buffer
_strlwr(buffer), _strlwr(four pattern strings from .data 0x1dbd0)
strstr(buffer, "vid_0471&pid_2500") -> return 5
strstr(buffer, "vid_0471&pid_2600") -> return 4
strstr(buffer, "vid_0471&pid_2100") -> return 3
strstr(buffer, "vid_0471&pid_0668") -> return 2
strstr(buffer, "vid_0471&pid_0666") -> return 1
else 0
```

The getter `0x17010` maps the raw word: 0 -> 0, **1..3 -> platform 1,
>= 4 -> platform 2**. So 0666/0668/2100 = generation 1,
2600/2500 = generation 2. The dispatch consequences:

- `xeyezHal_StartFlow` @0x16300: platform 1 -> the open state machine
  `0x13b70` (turn 50's decode - flash check, **the bitstream
  download** @0x10040, ChipIDVerify, CMOS_CFG 0xfd90, FPGA_CFG
  0xfc70, lens, LED); platform 2 -> `0xaea0`.
- `xeyezHal_DownLoadFpga` @0x14ba0: platform 1 -> the impl; platform
  2 -> **`mov eax, 1; ret`** - a no-op returning success, ZERO wire
  bytes.
- Same pattern for every other export (GetImageData, GetBlobBegin,
  UserLensParaRead, ... - each carries the 1/2 branch).

## 2. The generation-2 StartFlow (0xaea0)

```
state 2: 0x6df0(this, arg) - the OPEN:
    0x4ee0 GetMcuVersion (wire: 0x0008, 16-B reply, rlen 0x10)
    if version == "2600" (bootloader):
        read xeyezHal.ini [Version2.6] -> HexFileName
        0x6cc0 DownLoadHex (the 8051 flash: 0x0101 begin {size}
            -> 335 raw 64-B blocks -> 0x0201 verify {0x8000,size}
            -> full echo readback -> 0x0301 key -> 0x0401 launch)
        then wait: up to 20 x { Sleep(1000); 0x3b60 = cmd 0x000D }
            until the state query reports 5 (runtime), else -1008
    else (runtime): atoi(version); 2578..2582 -> state 3;
        2619..2625 (0xa3b..0xa41) -> state 2; log
        "MCU application program has run!"
    SetClassifier() (host) - must be nonzero for state 2
    [if this+0x413b4: lens read 0xab60]
state 0xb: 0x4860 LoadSetting - reads the CMOS/FPGA register-table
    ini keys (Rolling/Global x Blb/Img), 0x3210 ModifySetting
    (host-side memcpy into this+0x414e8/0x415b0/0x4167c) - NO wire
state 5: 0x6a50 CmosInit -> 0x6960:
    0x0004 CMOS_CFG_START -> ack (the ~1.2 s reply = sensor settle)
    0x0104 c=<idx> {00 38 + 56 B} (CMOS0_WRITE_REG, 0x4de0 - 0x38-B chunks)
    0x0104 c=<idx> {00 18 + 24 B}
    0x0204 c=<idx> readbacks (CMOS0_READ_REG, 0x4a90 - the echoes)
    0x0404 CMOS_CFG_END
    (per sensor: idx 2, then idx 3 - the byte at frame +4)
state 6: 0x6860 FpgaCfg:
    0x0003 FPGA_CFG_START
    0x0103 x N (8-B register chunks, 0x32a0)
    0x0203 x N (readbacks, 0x4920)
    0x0303 FPGA_CFG_END
state 9: return 2 (this unit's state).
```

## 3. The wire proof (cap7 re-decoded)

The turn-50 claim "the run1 pcap re-check contains zero bulk-out"
was an artifact: `pcap50_scan.py` treated xfer==1 as bulk, but
USBPcap's transfer enum is ISO=0, INTR=1, CTRL=2, **BULK=3**. The
corrected scanner (`research/scripts/cap7_session.py`, artifact
`cap7_session_histogram.txt`) reads cap7's 5,404 bulk packets and
finds THREE complete vendor connect cycles (t=46/216/257):

```
out 0103 -> in 0103 : 48   (6 per FPGA table x 3 cycles x writes+reads... see below)
out 0203 -> in 0203 : 48
out 0104 -> in 0104 : 32
out 0204 -> in 0204 : 32
out 0008 -> in 0008 : 16
out 0004/0404      : 16 each
out 0003/0303      : 8 each
out 0005           : 8
out 000d           : 7
out 0101/0201/0301/0401 : 3 each   (the flash, x3)
out 040f           : 2
```

**ZERO `7f 55 02 xx` frames. ZERO bulk writes above 64 B.** The 230-KB
bitstream never appears. The vendor ran full connects (flash, tables,
blob begin, version polls) WITHOUT the download - exactly what the
platform decode predicts. Also: no 0107 EEPROM reads in this capture
(connect never reached the license gates - it aborts earlier on this
unit's edition 'T'), and zero traffic on EP 0x83/0x03 in 300 s.

## 4. The generation-2 record plane: 0x0005 + 0x0205

- `xeyezHal_GetBlobBegin` (p2 impl **@0x8870**): flow frame
  `7f 55 05 00 00 00 00 00`, log "GET_CAL_INFO_START", then registers
  the StereoCameraBridge blob consumer (SetBlobFeatureMaxWidth).
  Called by `McuManager25::_InitBlobUpload` (the turn-33 chain) at
  the END of every connect. Cap7's steady state re-sends it ~10 s
  apart, each answered by a bare ack.
- `xeyezHal_GetBlobData` / `GetImageData` (p2 impls @0x7c00-0x8500):
  flow frame **`7f 55 05 02 00 00 00 00`**, **rlen 64** - the 64-B
  marker-record read. This is cmd `0x0205` - the "stream poll" our
  driver has sent since turn 35. The vendor's data thread reads it at
  `USBComFPS = 35`; the turn-35 xEyeThirdLens capture holds 2,963 of
  them WITH live records (code 04 = new frame + the LE frame
  counter). Our benches' unanswered 0x0205 = a device whose register
  phase was incomplete (one sensor, no framing) and whose blob flow
  was never begun.

## 5. The register-phase constants, byte-verified against the vendor files

Extracted `xeyez_Lobby.dat` with 7zz (NSIS payload; the engine
folder `$_6_`), read `xeyezHal.ini` + the table files:

| vendor file | bytes | our constant | match |
|---|---|---|---|
| `30fps_1/30fps_Global_0316_Cmos.txt` | 80 | `CMOS_TABLE_56` + `CMOS_TABLE_24` | **byte-identical** |
| `30fps_1/30fps_Global_blob_1LED.dat` | 46 | `CMOS_REG8_CHUNKS` | **byte-identical** |
| `30fps/30fps_Global_blob_1LED.dat` | 46 | - | differs at byte 34 (54->08) - the OLD table |
| `30fps/30fps_Global_image_2sensor_diff_1LED.dat` | 28 | - | image-mode variant (02->0b head, no 50/51/52 regs) |
| `Led_Scale_Fpga_v26.txt` | 40 | - | LED scale (58..6b -> 00) - not on the cap7 wire |
| `Global/Rolling_RW_0316_Cmos_v26.txt` | 2 | - | the single register 1d->01 |

The wire table bodies our driver already carried were right; the
FRAMING was missing (`0x0004`/`0x0404` per sensor, `0x0003`/`0x0303`
around the FPGA table, both sensors, writes-then-readbacks).
`init_cmos` now sends the full vendor shape (26 writes).

## 6. The DONE-frame correction (Gen-1 decode, for the record)

Re-reading the pushes at `DownLoadFpga_impl` @0x10130 bottom-up:
(8,8,1,0,0,1,1,2) -> a=2, b=1, c=FLAGS 1, d=0, word 0. The correct
DONE frame is `7f 55 02 01 01 00 00 00` - the turn-50 table had put
the 1 into the trailing word (`...00 00 00 01`). Fixed in
`protocol/fpga.rs` (`fpga_step_frame` now takes the flags byte).

## 7. Also this turn

- `xEyeUsb.ini` `[Config] DevicePlatform = 2` / `SimPlatform = 2` are
  DEAD config for the engine: "SimPlatform" appears in none of the
  engine DLLs, and the DevicePlatform strings xEyeUSB.dll carries
  read `.\xEye.ini` (the PC-vs-console mode persistence - a different
  file). The authoritative platform source is the PID detect.
- Run 14 (video) re-confirmed the video plane on the same unit: 3
  frames of 614,400 B, chA (even bytes) a real image (mean 109.4,
  sd 59.0, range 4-254), chB (odd bytes) flat (129.0 +- 4.3, row
  spread ~3, r(A,B) = -0.37) - the known two-channel-raster shape.
- The "poll cycle" is decoded: `0x0003` = FPGA_CFG_START, `0x0004` =
  CMOS_CFG_START, `0x0005` = GET_CAL_INFO_START, `0x000D` = the
  device-state query, `0x0404` = CMOS_CFG_END, `0x040F` = the
  LED-family command - the vendor recovery loop re-sending bare
  fragments of the register-phase commands.

## 8. Driver deliverables of this turn

- `protocol::Platform { Gen1, Gen2 }` + `Platform::from_pid` (the
  0x16dd0 table), printed and gated on by the records bench.
- `RuntimeSession::init_cmos` rewritten to the full vendor register
  phase (both sensors framed, the FPGA table framed, all writes then
  all readbacks - 26 writes, byte-pinned by the new golden tests).
- `RuntimeSession::{blob_begin, poll_stream_raw}` +
  `Session::{wrap, blob_begin, poll_stream_raw}` - the Gen-2 record
  flow; the command constants renamed to their vendor semantics
  (CMD_CMOS_CFG_START/END, CMD_FPGA_CFG_START, CMD_BLOB_BEGIN,
  CMD_BLOB_DATA, CMD_STATE_QUERY, CMD_LED_040F).
- `fpga_step_frame(cmd, flags, word)` + the corrected DONE frame; the
  download is documented Gen-1-only.
- The records bench is now the T15 platform-aware flow: [4/7] skips
  the bitstream on Gen-2 (`--fpga` forces, `--fpga-only`), [5/7]
  probes `0x0005` + reads `0x0205` blob records at the 35-ms cadence
  with raw dumps; `--ens` keeps the entire Gen-1 plane.
- 170 tests green in both feature states (+4: platform decode, blob
  frames, the raw-record keeper, the vendor-framing init), nightly
  fmt clean, examples warning-free.

## 9. The next bench decides (T15 / T16)

```
cargo run --features usb --example records -- --cmos --frames 10
```

- records answering code 04 (NEW frames) = the Gen-2 marker plane is
  LIVE; the blob payload layout is the next decode.
- records answering but all code 00 = the pipeline is up but not
  producing; **T16 = the A/B with a video session running at the
  same time** (the vendor's live 0x0205 records were all captured
  with an app consuming them).
- `0x0005` itself silent = rerun on a fresh landing; if persistent,
  the StereoCameraBridge/classifier gates are the next decode.

Artifacts: `artifacts/hal_platform_detect_0x16dd0.txt` (the detect +
getter), `artifacts/hal_platform_dispatches.txt` (StartFlow +
DownLoadFpga dispatches), `artifacts/hal_startflow_gen2_0xaea0.txt`,
`artifacts/hal_gen2_open_0x6df0.txt`, `artifacts/hal_gen2_cmos_fpga_cfg.txt`
(CmosInit/FpgaCfg), `artifacts/hal_gen2_table_writers.txt` (the
0x0104/0x0204/0x0103/0x0203 helpers), `artifacts/hal_gen2_getblobbegin_0x8870.txt`,
`artifacts/hal_gen2_getmcuversion_0x4ee0.txt`,
`artifacts/hal_gen2_flow_0x30a0.txt`, `artifacts/cap7_session_histogram.txt`
(the corrected cap7 decode). Scripts: `research/scripts/cap7_session.py`
(the corrected USBPcap scanner - BULK = 3), `dis51_hal.py` (disasm
with export/IAT/GBK-string annotation), `xref51.py` (opcode-scan
caller finder), `scan51_flow30a0.py` (every 0x30a0 call site with its
push pattern - the platform-2 command table).
