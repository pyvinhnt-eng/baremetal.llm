# Touch retest after the pin driver change (5a5c093)

HARDWARE VERIFIED, one session, POCO F3, 2026-12-22, kernel 64590b0, `bmllm.mode=tui bmllm.touch=on`.

* Chip id 0x5652, firmware 29. Single taps opened Chat, Benchmark, System and Config; the owner typed and
  sent prompts by touch. No touch error in the recording (`touch-retest-taps.log`).
* Scrolling and two-thumb typing: no result recorded.
* Found: the System page flashes on each refresh; a prompt sent within 60 s of an answer is queued with only
  a small notice; three of five started answers ended with `RapidRise` (this kernel has no thermal brake), and
  the fifth had only just started when the recording ended.
