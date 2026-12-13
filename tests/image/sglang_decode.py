"""An LLM's decode under zlocm, end to end: sglang's offline engine (its defaults for the GPU, which on gfx950 are
aiter's attention, CK's prefill kernels and decode in HIP graphs) generates greedily from a model, and every token
it picks is checked against the model on the CPU in float32, fed the same tokens: the CPU's log-probability of the
token picked is within 0.25 of the CPU's best (bfloat16 on the GPU can flip near ties, not pick unlikely tokens), and
within 0.25 of the log-probability sglang reports for it.

usage: sglang_decode.py MODEL_DIR [ENGINE_ARGS_JSON]"""

import json
import sys

import torch

PROMPTS = ["The capital of France is", "1, 2, 3, 4, 5,", "def fibonacci(n):"]
TOKENS = 32
TOLERANCE = 0.25


def main():
    import sglang as sgl
    from transformers import AutoModelForCausalLM

    path = sys.argv[1]
    extra = json.loads(sys.argv[2]) if len(sys.argv) > 2 else {}
    llm = sgl.Engine(model_path=path, mem_fraction_static=0.3, log_level="error", **extra)
    outs = llm.generate(PROMPTS, {"max_new_tokens": TOKENS, "temperature": 0}, return_logprob=True)
    cases = list(zip(PROMPTS, outs, (TOKENS,) * len(PROMPTS), strict=True))
    single = llm.generate([PROMPTS[0]], {"max_new_tokens": 13, "temperature": 0}, return_logprob=True)
    cases.append((PROMPTS[0], single[0], 13))
    tok = llm.tokenizer_manager.tokenizer
    llm.shutdown()

    model = AutoModelForCausalLM.from_pretrained(path, dtype=torch.float32)
    worst = 0.0
    for prompt, out, length in cases:
        picked = out["meta_info"]["output_token_logprobs"]
        ids = tok(prompt).input_ids
        new = [t for _, t, _ in picked]
        with torch.no_grad():
            logits = model(torch.tensor([ids + new])).logits[0, len(ids) - 1 : -1].log_softmax(-1)
        print(json.dumps([prompt, out["text"]]))
        assert len(new) == length, f"expected {length}, got {len(new)} tokens"
        for n, (logprob, t, _) in enumerate(picked):
            gap = (logits[n].max() - logits[n, t]).item()
            off = abs(logits[n, t].item() - logprob)
            worst = max(worst, gap, off)
            assert gap < TOLERANCE, f"token {n} {tok.decode([t])!r}: {gap:.3f} below the CPU's best " \
                f"{tok.decode([logits[n].argmax().item()])!r}"
            assert off < TOLERANCE, f"token {n} {tok.decode([t])!r}: log-probability {logprob:.3f}, CPU's " \
                f"{logits[n, t].item():.3f}"
    print(f"worst {worst:.3f}")
    print("sglang decode ok")


if __name__ == "__main__":
    main()
