# backups/ - the chat context backups of the idong100 reverse-engineering project

One file per archived conversation state, oldest first. Each backup is
the compressed context of one working turn: what the bench run showed,
what was decoded from the vendor stack, what was implemented, and what
the next bench decides. The `download/` zips of each turn carry the
same md files plus the turn's binary artifacts; the md files are the
durable copy and live here from turn 53 on.

| file | turn | what it decided |
| --- | --- | --- |
| `chat_context_backup_2026-11-18.md` | - | the first research state (EEPROM + bring-up groundwork) |
| `chat_context_backup_2026-11-23.md` | - | the capture-based protocol decode state |
| `chat_context_backup_2026-11-25_turn31.md` | 31 | the runtime protocol + flash decode state |
| `chat_context_backup_2026-11-26_turn33.md` | 33 | the `_InitBlobUpload`/identity state |
| `chat_context_backup_2026-11-27_turn39.md` | 39 | the src/ restructure + flash gate state |
| `chat_context_backup_2026-11-29_turn51.md` | 51 | T14 DECIDED: the unit is Gen-2, the bitstream is never sent, the records are `0x0205` blob reads |
| `chat_context_backup_2026-11-29_turn52.md` | 52 | the GitHub push unblocked via PAT: main at the turn-51 state (5254432) |
| `turn52_push_record.txt` | 52 | the exact push + verification transcript of turn 52 |

Standing rules (from the project): English only; a backup + zip per
turn; the GitHub PAT is never printed or stored (it traveled inline in
exactly one push command per turn); pure cmd .bat files, no PowerShell;
never full cargo builds (`-j 2`).
