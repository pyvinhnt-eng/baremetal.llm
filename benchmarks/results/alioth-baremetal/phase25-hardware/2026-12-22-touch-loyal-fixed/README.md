# Loyal in the touch chat after the jam fix (2026-12-22)

HARDWARE VERIFIED on the owner's POCO F3, commit 309f3be, RAM boot, driven by the owner. Follows `../2026-12-22-touch-loyal`, where the turn after a Stop stalled for 26 s and ended with `BrakeUnconfirmed`.

| Check | Result |
|---|---|
| Turn after a Stop | first token 7.4 s, 52-token reply, no error |
| Stop to idle | 171 and 83 ms |
| Prompt step (8 tokens) | 3.0 to 4.1 s |
| Page change while a prompt is read | opens when the running step ends |
| Page change while a reply is written | the reply goes on |
| Heat brake | engaged, confirmed and released in all 5 turns; peak about 61 C |
| Decode on the two long replies | 1.07 and 1.09 tok/s |

Time to the first token was 7.0 to 8.5 s for 15 to 17 tokens and 14.0 s for the longest prompt. The brake engages about 3 s into every turn.
