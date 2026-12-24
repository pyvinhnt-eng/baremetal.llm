# LFM3-Omni-2B

Text, pictures, sounds and speech, on the CPU. Pictures and sounds come from a
computer over the USB cable, and speech goes back as a sound file. Video and the
phone's camera, microphone and loudspeaker are not supported.

| Item | Value |
|---|---|
| Model | `LiquidAI/LFM3-Omni-2B-GGUF`, revision `d508b88f08a5b4286f2d2805a6a8d69a0ff44c72` |
| Text file | `LFM3-Omni-2B-Q4_0.gguf`, 1049617920 bytes, SHA-256 `6d2273a383b92dd7c5db0eb4c8dfeae13e805b485a6621c4b391ae179c2b5f28` |
| Encoders and voice | `mmproj-LFM3-Omni-2B-Q4_0.gguf`, 270576544 bytes, SHA-256 `c7341273f1757b33ccd9e6f8b17007eb81307d26c90d8c36c22efb45fd3d82eb` |
| Licence | LFM Open License 1.0; the files are not in this repository |
| Reference | llama.cpp b12099, unpatched, CPU |

## Results

- HOST TESTED: 343 tokenizer cases equal. Four prompts (30, 661, 47 and 10
  tokens), fed the reference's tokens: the five best logits of every step are
  within 0.44. The limit of 0.6 was set beforehand from the reference itself,
  whose two attention kernels differ by up to 0.58. Two of 146 steps chose
  another token, both where the reference's lead was below that limit.
- HOST TESTED: a stopped step leaves no trace, repacked weights and a restored
  checkpoint give bit-identical logits, chats have the tokens of the model's own
  template, damaged headers are refused.
- EMULATED: `tools/qemu-lfm3.sh`, 16 greedy tokens equal and one chat turn.
- BARE-METAL HARDWARE VERIFIED, 2026-12-24, POCO F3, one run: 40 of 40 greedy
  tokens equal to the reference (64 generated). Load 6.6 s with the checksum
  verified. Prompt 45.8 tokens/s (10 tokens), reply 13.96 tokens/s over 63
  steps, with the heat brake at work for part of them; highest 53.9 C.

- BARE-METAL HARDWARE VERIFIED, 2026-12-24, touch interface, models changed on
  its Models page, one run each way:

  | Boot | Change | Time | Then |
  |---|---|---|---|
  | Loyal on the GPU | to LFM3 | 14.0 s | 10.5 to 15.3 tokens/s, first token after 0.55 to 0.8 s |
  | | back to Loyal | 33.1 s | 2.50 tokens/s (2.48 before) |
  | LFM3 on the CPU | to Loyal | 43.1 s | 1.05 tokens/s: this boot has no GPU |
  | | back to LFM3 | 12.9 s | 13.3 tokens/s |

  A reply of 256 tokens reached 62.0 C; the stop is at 65 C.

## Text on the CPU and the GPU

LFM3 stays on the CPU. Three rounds in rotating order, 40 tokens each, all with
the tokens of the reference (BARE-METAL HARDWARE VERIFIED):

| Share on the GPU | Prompt, tokens/s | Reply, tokens/s |
|---|---|---|
| none | 45.81, 42.82, 42.83 | 13.90, 14.77, 14.84 |
| 20 % | 50.09, 50.08 | 13.50, 13.46 |
| 33 % | 49.73, 49.66, 49.72 | 14.88, 14.88, 14.89 |
| 60 % (one run) | 31.08 | 11.34 |

The best share gains under 1 % in the reply and 16 % on a prompt of ten tokens.
That is not worth the GPU's memory and a second code path.

## Web page over the cable

`bmllm.net=usb` makes the phone a CDC-ECM network card beside the serial port
(`crates/usb-acm`, `platform/alioth/src/usb`), with one web page
(`crates/web-chat`, `kernel/src/web.rs`). The page is at `http://192.168.77.1`;
its six-digit code is on the System page. The computer gets an address but no
route and no name server, so its own connection is untouched. Without the
bootarg the USB device is as before.

On the phone with macOS (BARE-METAL HARDWARE VERIFIED, one boot each):

- the page in 3 to 5 ms, a small request in 0.6 ms (median of 30);
- live replies, Stop, saved chats, opening one and going on;
- LFM3 to Loyal 43.7 s and back 10.3 s; the page finds the phone again;
- five forced disconnects, three in a reply: the page was back within 4.5 s
  each time and every reply went on where it was;
- no code or a wrong one: 401.

The console port first appeared on the Mac more than 60 s after the first boot
with this USB configuration, and after 21 s on the next one. Why the first took
so long is not known.

Cable pulled by hand, 2026-12-24 (BARE-METAL HARDWARE VERIFIED, one boot): four
times for 7 to 21 s, once in a reply. The console resumed each time with no byte
lost, and the reply was complete. Finger taps:

| | Taps | Touch read to drawn, median and longest | Finger to drawn, median and longest |
|---|---|---|---|
| Idle, cable in and out | 10 | 13.2 and 14.6 ms | not recorded |
| In the reply, cable out for most of it | 11 | 0.2 and 21.5 ms | 10.1 and 43.6 ms |

Too few taps for a 95th percentile. No slow loop was logged, and the
owner felt no lag.

## Pictures

The page opens a picture, makes it at most a megapixel and sends the pixels, so
the phone never reads JPEG or PNG. The engine gives it at most 256 tokens
(`crates/inference-core/src/vision.rs`).

- HOST TESTED: with the F16 file the embeddings are 0.72 % from the reference;
  its own two attention kernels are 0.54 % apart.
- HOST TESTED, **limit missed**: with the Q4_0 file, which the phone uses, they
  are 4.3 % from the reference's exact kernel and 3.6 % from its other one, mean
  cosine 0.99911. The limits set beforehand were 3.6 % and 0.99936. The Q4_0
  file itself is 38 % from the F16 one, so its rounding is by far the larger
  error. Three questions about a drawing have the reference's tokens.
- BARE-METAL HARDWARE VERIFIED, one run each: "Red", "Square" and "2" to those
  questions, "MEN WALK ON MOON" read from a photographed newspaper.
- **Slower than estimated.** Looking takes 5.4 to 6.9 s, where 3 s had been
  estimated, and reading its 230 to 256 tokens about 6 s more: the first word
  comes after 11 to 14 s. A second question about the same picture: 0.4 s.
- **The GPU was not tried for this.** About two thirds of the encoder's time on
  the Mac is products of Q4_0 matrices, a third attention. The GPU's best share
  makes the same kind of product 16 % faster (see the text above), so it is
  INFERRED to save well under a second of the 5.4 to 6.9 s.

## Sounds

The page turns a sound file of at most a minute into 16 kHz mono samples
(`crates/inference-core/src/audio.rs`).

- HOST TESTED: embeddings of two spoken clips are 1.4 and 1.5 % from the
  reference with the Q4_0 file, where its own kernels are 1.3 and 1.5 % apart.
  The limit set beforehand was 3.6 %.
- HOST TESTED: the replies have the reference's tokens but for one, where its
  lead was 0.33, below the 0.6 allowed for text.
- BARE-METAL HARDWARE VERIFIED, one run: a clip of 3.7 s is heard in 0.6 s and
  written down correctly, the first word after 1.8 s. A spoken "What is the
  capital of France?" is answered with "Paris" after 1.3 s.

- BARE-METAL HARDWARE VERIFIED, one run: a whole minute, the longest allowed, is
  heard in 10.0 to 10.6 s and takes 784 of the 2,048 tokens; the first word
  comes after 26 to 28 s, with the heat brake at work. Asked to count a sentence
  repeated in it, the model said six; it is there nine times. The reference was
  not asked.

## Speech

A button on the page has the model say its last reply, in a session of its own,
so the chat is not changed (`crates/inference-core/src/speech.rs`). It says at
most 400 tokens and at most a minute, in English with the model's female voice.

- HOST TESTED: always fed the reference's codes, 390 of 444 codes are the same;
  the others are near-ties or follow from one in the same frame. The largest
  lead overturned in a first pass, where nothing comes before, is 0.09. The reference's own kernels differ in 24. The sound made from the same
  codes is 2.4 % from the reference, as are its own two kernels.
- HOST TESTED: the reference, given three freely spoken sentences, wrote down
  every word.
- BARE-METAL HARDWARE VERIFIED, one run: two replies, written down correctly by
  the reference. 2.5 s of speech took 3.6 s. The first use also reads the voice,
  about 2 s. Stopping halfway works, and the chat goes on.

A chat with a picture or a sound can be read again later but not continued,
as they are not saved. None of this section's or the last two's work was run in
QEMU, which has no page.

## On the phone's storage

The file is in the DSU's second image, `userdata_gsi` (2 GiB), which Android
allocated and nothing used. The encoders and the voice are one file there, in
`encoders/`, read at first use and checked against its SHA-256. Loyal's image
was not written. The kernel shows both
images as one read-only volume (`platform/alioth/src/ufs_dsu.rs`).
