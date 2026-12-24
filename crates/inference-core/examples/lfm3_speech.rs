//! `lfm3_speech MODEL MMPROJ ORACLE_TEXT OUT [SEED]`: speaks after the prompt
//! printed by `tools/lfm3/speech_oracle.cpp`, always fed the reference's codes,
//! and prints which of ours differ. With a seed, speaks freely as the model
//! asks. Writes the sound as f32.
use backend_aarch64::Aarch64;
use backend_api::{CpuExecutor, OpCounters};
use inference_core::speech::{Choice, Frame, SpeechDecoder};
use inference_core::{KvType, Model, NoHook, Session, SessionOptions};
use model_format::{Gguf, Limits};
use platform_api::{CpuFeatures, InlinePool};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let read = |p: &str| std::fs::read(p).unwrap();
    let (model, mmproj) = (read(&a[1]), read(&a[2]));
    let model = Model::load(&Gguf::parse(&model, &Limits::default()).unwrap()).unwrap();
    let speech = SpeechDecoder::load(&Gguf::parse(&mmproj, &Limits::default()).unwrap()).unwrap();
    let text = std::fs::read_to_string(&a[3]).unwrap();
    let ids = |line: &str| -> Vec<u32> {
        let words = line.split(' ').skip(1).take_while(|w| *w != "lead");
        words.map(|w| w.parse().unwrap()).collect()
    };
    let prompt = ids(text.lines().next().unwrap());
    let theirs: Vec<Vec<u32>> = text
        .lines()
        .filter(|l| l.starts_with("frame"))
        .map(ids)
        .collect();
    let backend = Aarch64::new(CpuFeatures {
        neon: true,
        dotprod: true,
        fp16: true,
        ..Default::default()
    });
    let counters = OpCounters::new();
    let exec: CpuExecutor<'_, dyn compute::Backend + '_> = CpuExecutor::new(&backend, &counters);
    let options = SessionOptions {
        context_len: 1024,
        max_bytes: u64::MAX,
        kv_type: KvType::F32,
    };
    let mut s = Session::new(&model, options).unwrap();
    s.set_hidden_only(true);
    s.prefill(&prompt, &backend, &InlinePool, &mut NoHook)
        .unwrap();
    let seed: Option<u64> = a.get(5).map(|s| s.parse().unwrap());
    let choice = match seed {
        None => Choice {
            temperature: 0.0,
            seed: None,
            ..speech.choice()
        },
        seed => Choice {
            seed,
            ..speech.choice()
        },
    };
    let (mut spoken, mut wrong): (Vec<Frame>, usize) = (Vec::new(), 0);
    let (mut thinking, mut coding) = (0.0, 0.0);
    for i in 0..600 {
        let t = Instant::now();
        let ours = speech
            .frame(&exec, &InlinePool, s.hidden(), &spoken, choice)
            .unwrap();
        coding += t.elapsed().as_secs_f64();
        let mut next = ours;
        if seed.is_none() {
            let Some(theirs) = theirs.get(i) else { break };
            let theirs: Frame = std::array::from_fn(|c| theirs[c] as u16);
            let theirs = (!theirs.contains(&2016)).then_some(theirs);
            // Later codes of a frame depend on the earlier ones of ours.
            for (c, (o, t)) in ours
                .iter()
                .flatten()
                .zip(theirs.iter().flatten())
                .enumerate()
            {
                if o != t {
                    wrong += 1;
                    println!("frame {i} code {c}: {o} not {t}");
                }
            }
            if ours.is_some() != theirs.is_some() {
                println!(
                    "frame {i}: ours ends {}, theirs {}",
                    ours.is_none(),
                    theirs.is_none()
                );
            }
            next = theirs;
        }
        let Some(frame) = next else { break };
        spoken.push(frame);
        let t = Instant::now();
        s.set_media(prompt.len() + i, speech.feedback(&frame).unwrap())
            .unwrap();
        s.decode(0, &backend, &InlinePool, &mut NoHook).unwrap();
        thinking += t.elapsed().as_secs_f64();
    }
    let t = Instant::now();
    let out = speech
        .sound(&exec, &InlinePool, &spoken, &mut |_, _| true)
        .unwrap();
    println!(
        "{} frames, {wrong} differ, {:.2} s of sound; text model {thinking:.2} s, codes {coding:.2} s, sound {:.2} s",
        spoken.len(),
        out.len() as f64 / 24000.0,
        t.elapsed().as_secs_f64()
    );
    let raw: Vec<u8> = out.iter().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(&a[4], raw).unwrap();
}
