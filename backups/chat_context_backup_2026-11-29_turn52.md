# Chat context backup - turn 52 - 2026-11-29

Project: idong100 (Toltech / i-dong "idong Sensor V2.6.0.6", USB 0471:2600
boot -> 0471:2500 running). Repo:
https://github.com/thomas7475/Idong100.git (main 5254432 = the turn-51
state, PUSHED AND VERIFIED ON GITHUB this turn). The T15 bench command
is at the bottom.

## User message of turn 52

"use the ttry the push again if not working usee the tokenn" + a fresh
fine-grained PAT (used transiently, never printed or stored) + the
turn-51 deliverables attached (idong100_turn51.zip, chat_context_backup
2026-11-29_turn51.md). The ask: unblock the GitHub write that turn 51
could not do (the MCP GitHub App hit "403 Resource not accessible by
integration" on branch create).

## What turn 52 did - THE PUSH IS DONE

1. Local state re-verified first: /home/z/my-project/idong-repo at
   5254432 on main, clean tree, parent b898e3e (turn 50); origin =
   plain https URL with NO embedded credentials (a plain push was never
   going to work from this sandbox).
2. The plain push retried, as asked: "fatal: could not read Username for
   'https://github.com'" - non-interactive sandbox, no credential
   helper, nothing cached.
3. The PAT path: ONE git push with the token inline in the push URL only
   (never in a file, never in a remote config, never echoed - the
   command output was masked in the log). Result:
   `b898e3e..5254432  main -> main`.
4. Verified from the READ side (GitHub plugin, list_commits): remote
   main = 5254432fa9913c605c5a2ab03dfad86dccc78c1e with the full
   turn-51 commit message; history reads 5254432 -> b898e3e -> 22ec28c
   (turn-49 merge) as expected.
5. Local refs synced: refs/remotes/origin/main = 5254432, `git status`
   clean "## main...origin/main" with no ahead/behind.
6. The MCP plugin WRITE path remains blocked (the App is still not
   authorized for write on Idong100 - not retested this turn, not
   needed): git + PAT is the working push path. If a future turn needs
   plugin writes: GitHub -> Settings -> Applications -> give the app
   access to Idong100; otherwise a PAT with repo Contents write works.

## Where the project stands (unchanged from turn 51, now published)

- THE PLATFORM DECODE: this unit is Gen-2 hardware (PID 2500/2600 ->
  generation 2 in the xeyezHal 0x16dd0 table); the vendor NEVER sends
  the bitstream to it (xeyezHal_DownLoadFpga is a no-op returning
  success @0x14bdd; the FPGA configures from an on-board PROM), so the
  T14 FPGA_DOWNLOAD_START silence was CORRECT device behaviour.
- The driver decodes the platform from the PID and the T15 bench is
  platform-aware: [4/7] skips the bitstream on Gen-2 (--fpga forces,
  --fpga-only runs just it), [5/7] runs the 0x0005 GET_CAL_INFO_START +
  0x0205 GetBlobData record probe (64-B records @ the 35-ms vendor
  cadence, raw dumps).
- 170 tests green in BOTH feature states; all code under software/src/
  (structure fixed turn 39); 8051 flash upload done (T8 PASS x2,
  FLASH_CONFIRMED; re-confirmed on the Gen-2 open flow - the vendor
  flashes on every bootloader landing); calibration off-by-one and
  V4L2 port matching fixed in earlier turns; video plane streams
  (run 14: 3 frames, chA sd 59 real image, chB 129.0 +- 4.3 flat).

## NEXT BENCH (T15) - on the machine with the sensor attached

```
cargo run --features usb --example records -- --cmos --frames 10
```
- records answering code 04 (NEW frames) = the Gen-2 marker plane is
  LIVE; the blob payload layout is the next decode (pair the dumps with
  classifying.dll's input model).
- records answering but all code 00 = T16: the A/B with a video session
  running at the same time.
- 0x0005 itself silent = rerun on a fresh landing; if persistent the
  StereoCameraBridge/classifier gates are the next decode target.
- --ens keeps the Gen-1 ENS plane, --fpga forces the bitstream.

## Standing rules

English only; zips + chat backup in download/ every turn; PAT never
printed or stored (inline in the one push command only); pure cmd .bat,
no PowerShell; never full cargo builds (use -j 2).

## Open threads

- T15 bench run on the real sensor (the command above).
- The 0x0205 blob payload layout decode (needs the T15 dumps).
- P4 ROS 2 rclrs glue: still pending a ROS 2 install.
