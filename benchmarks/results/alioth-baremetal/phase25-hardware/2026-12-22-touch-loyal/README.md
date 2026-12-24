# Loyal 27B in the touch chat: Stop works, the next turn jams

HARDWARE VERIFIED (**one failure**), one session, POCO F3, 2026-12-22, quanliew28/p25-combined at d9d059e, governor on.

| Turn | Result |
|---|---|
| 1 | 32 tokens, 0.93 tok/s, first token 4.0 s, ended by itself |
| 2 | stopped by the owner after 14 tokens; **stop delay 32 ms** |
| 3 | **FAILED**: first token after 26.2 s, then `BrakeUnconfirmed` stop at 43.8 C after 1 token |

Owner: "the whole thing is jammed for a while". In tui mode the thermal guard is polled only between engine
steps (`before_step` in `kernel/src/tui_mode.rs`). One Loyal prompt step took 16.5 s, so the brake held the lowest
clocks for the whole step, and its 2 s confirmation limit had passed at the next poll. The stop was not caused by
a high temperature. Turn 3 also had to read the stopped turn again. About 30 s between the two live logs were not
recorded.
