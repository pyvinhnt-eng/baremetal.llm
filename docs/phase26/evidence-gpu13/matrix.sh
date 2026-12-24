# Runs on the phone, detached. One run at a time; order reversed on even rounds.
cd /data/local/tmp/p26 || exit 1
O=matrix; mkdir $O || exit 1
Q0=/data/local/tmp/qwen3.5-0.8b-q4_0.gguf; QK=/data/local/tmp/p23/qwen3.5-0.8b-q4_k_m.gguf
P="The city library opens at nine in the morning and closes at eight in the evening. Students often come after school to read, to borrow books and to work on projects together at the long tables near the windows."
wk() { dumpsys power 2>/dev/null | grep mWakefulness= | head -1 | sed 's/.*=//'; }
temp() { dumpsys battery | sed -n 's/^ *temperature: //p'; }
# Keeps the screen on, from the slow cores.
(while :; do taskset 0f input keyevent 224; sleep 4; done) & K=$!
trap 'kill $K' EXIT
one() { # config copies round
  c=$1; n=$2; f=$O/$1-$2-$3
  text=$P; i=1; while [ $i -lt $n ]; do text="$text $P"; i=$((i+1)); done
  m=$Q0; g="--gpu --gpu-all --gpu-max-clock"
  case $c in
    cpu) x= ;;
    cpuk) x=; m=$QK ;;
    pre20) x="$g --prefill-gpu-share 20 --prefill-backend share --decode-backend cpu" ;;
    both33) x="$g --gpu-share 33" ;;
    pre100) x="$g --decode-backend cpu" ;;
  esac
  w0=$(wk); t0=$(temp)
  ./bmllm run --model $m --prompt "$text" -n 32 --context 1100 --affinity fast --print-token-ids $x >$f.txt 2>&1
  echo "$c $n $3 exit=$? wake=$w0/$(wk) batt=$t0/$(temp)" >>$O/log.txt
}
sleep 2
for rep in 1 2 3 4 5; do
  for n in 3 6 12 24; do
    s="cpu pre20 both33"; [ $((rep % 2)) = 1 ] || s="both33 pre20 cpu"
    [ $rep -gt 2 ] || s="$s pre100 cpuk"
    for c in $s; do one $c $n $rep; done
  done
done
echo done >>$O/log.txt
