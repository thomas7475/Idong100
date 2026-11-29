# Chat context backup - turn 31 - 2026-11-25

Project: idong100 (Toltech / i-dong "idong Sensor V2.6.0.6", USB 0471:2600
boot -> 0471:2500 running). Repo:
https://github.com/thomas7475/Idong100.git (main 5cfd85d, project/state
08c8495, chat/context cd6c630). Phase 2: USBPcap capture kit + driver.

## User message of turn 31

"The fix is not working the dll gets placed but i still get the up sell
message, research a more robust fix patch the software itself if needed but
make sure it is robust and working." (with the turn-30 .bat console echo:
file copied, registry Location written to a doubled path
C:\Program Files (x86)\TOLTech\xeyez_engine\xeyez_engine\Chs, and cmd
choking on the English prose lines - "Der Befehl 'appear' ist entweder
falsch geschrieben..."), a fresh PAT and v2.6.0.6.zip re-upload.

Standing rules: English only; zips + chat backup in download/ every turn;
PAT never printed or stored; pure cmd .bat, no PowerShell.

## Turn-30 defect analysis (owned plainly)

1. The shim ConfigManagement.dll was malformed (export table written at
   wrong optional-header offsets; a real loader may reject or misread it).
2. The .bat shipped with LF line endings, so cmd executed the English
   prose as commands (the user's console output proves it).
3. The default INSTALLDIR was guessed, not validated; the user's machine
   had the install under C:\Program Files (x86)\TOLTech\xeyez_engine\...
   (the echoed value shows a doubled \xeyez_engine\xeyez_engine\Chs path).
4. No WOW6432Node handling; no verification; no restore.

## What turn 31 delivered instead (the robust fix)

Patched the vendor DLL itself - xEyeUSB.dll 2.6.0.6, byte-identical in
xeyez_alone AND xeyez_Lobby installs (md5 00563d0f5c49d1d132e1475ee8f4841b):

  file 0x7520 (VA 0x10007520): 55 8B EC -> 31 C0 C3  (edition check:
      xor eax,eax; ret - always "valid")
  file 0x77d0 (VA 0x100077d0): 55       -> C3         (upsell+close: ret -
      the MessageBox + SendMessageA(0xBD9) + MSVCR80!exit(-1) never runs)

Exactly 4 bytes; everything else identical (sha256
f018386028dde03e699bcbf7485ec42ac44c33e613acdffadbfcd0f1988f1173 ->
e856624d79d354d4319d715d8e79cf93e7121a14dccdeb73bd086e11c8bdeb33).
Not Authenticode-signed; CheckSum left as vendor value.

Verification performed here:
- 372 PEs scanned: upsell text exists ONLY in xEyeUSB.dll (phone also as
  UTF-16 in xEyeSetupHelper.dll) - no second box source.
- Unicorn emulation of the real bytes, 23 scenarios: original shows box +
  exit on every failure path (23/23); patched never, keeps running
  (23/23); two negative-control builds fail (17/23) as designed.
- LIEF structural check: machine/entry/17 imports/21 exports intact.
- Sandbox cannot run 32-bit Windows binaries (wine64-only, i386-windows
  empty, no wine32 package, no cross-compiler) - the final real-loader
  proof happens on the user's Win7 machine; the kit's verify .bat is the
  instrument for that.

## The kit (download/idong100_patch31, zip idong100_patch31_kit.zip)

- xEyeUSB\xEyeUSB.dll (patched) + xEyeUSB\xEyeUSB.dll.orig (vendor ref)
- patch_idong_alive31.bat (Administrator): auto-find install
  (C:/D:\TOLTech, Program Files + (x86), registry Location incl.
  Wow6432Node), refuse foreign builds (size + fc /b against both refs),
  backup xEyeUSB.dll.idong31-backup, copy, fc /b self-check with rollback.
- restore_idong31.bat (undo) + verify_idong31.bat (read-only check).
- README.txt. All .bat pure cmd, CRLF, ASCII-only, if-exist chain for
  folders (no for-in parenthesis traps). Decision logic simulated in
  Python over a fake tree: unpatched->DONE, patched->no-op, foreign build
  ->refuse, restore->byte-identical to vendor.

## Next step for the user

1. Unzip idong100_patch31_kit.zip (e.g. to C:\idong_patch31).
2. Right-click patch_idong_alive31.bat -> Run as administrator. If it
   cannot find the install, add one line with the folder and rerun.
3. Start the idong software - no upsell box, no exit, tray menu R/P/S/I/G/X
   functional while the engine runs.
4. Then the capture: run the vendor session until the live camera image
   shows, keep ~60 s, USBPcap capture - that session should contain the
   DSP/FPGA upload and the isochronous camera stream.
5. Turn-30 registry entries now irrelevant; optional cleanup:
   reg delete "HKLM\SOFTWARE\TOLTech" /f (Administrator).

Tools this turn (scripts/): patch31.py (patch+manifest), emu31.py
(Unicorn matrix), scan31/research31/sigscan31 (payload scan),
pe31/strs31/xrefs31 (analysis helpers), kit31.py (kit finalize/lint/sim).
