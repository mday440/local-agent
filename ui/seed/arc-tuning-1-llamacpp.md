# Intel Arc + llama.cpp (Vulkan) tuning

Shiba10G runs local models on an Intel Arc B570 (10 GB) via llama.cpp's Vulkan backend
(llama-server). Getting good speed and avoiding out-of-memory is about fitting the model + KV
cache in 10 GB.

## The VRAM budget
Total VRAM must hold: model weights + KV cache (context) + a little overhead. On a 10 GB card:
- **Model weights** ≈ (params × bits_per_weight) / 8. Q4_K_M ≈ ~4.5 bits/weight. So an 8B at
  Q4_K_M ≈ ~4.5–5 GB; a 14B at Q4 ≈ ~8–9 GB (tight); a 7B at Q5/Q6 ≈ ~5–6 GB.
- **KV cache** grows with context length and model size — roughly hundreds of MB to a couple GB at
  8k–16k context for an 8B. Bigger context = more VRAM; this is often what tips you into OOM.
- Leave ~0.5–1 GB headroom for the desktop/other apps.

## Knobs (llama-server)
- `-ngl / gpu_layers`: layers offloaded to GPU. Set high (99) to keep the whole model on the Arc.
  If the model is too big for VRAM, lowering this spills layers to CPU/RAM — correct result, much
  slower. Prefer a smaller/quantized model that fits fully over spilling.
- `-c / ctx-size`: context window. Bigger = more KV VRAM and slower prompt processing. Pick the
  smallest that fits the task (8k–16k is a sane range here). With parallel slots, total context is
  split across slots.
- `--parallel / slots`: concurrent requests (lets two agents run at once). Each slot gets
  ctx/slots, so more slots = less context per agent. Balance parallelism vs per-agent context.
- Quantization: Q4_K_M is the usual speed/quality/size sweet spot. Q5/Q6 is higher quality but
  bigger; Q3 is smaller but noticeably worse. Match the quant to what leaves room for your context.

## Choosing a model for this card
- Default workhorse: an 8B at Q4_K_M, full GPU, 8k–16k context — fits comfortably, fast.
- Coding tasks: a code-specialized 7–8B (e.g. Qwen2.5-Coder) at Q4.
- Stretch: a 14B at Q4 can fit but leaves little room for context/other apps — only if quality
  matters more than speed, and keep context modest.
- The real speed/quality ceiling is the GPU and its VRAM. CPU barely affects token generation when
  the model is fully on the GPU; it matters for the agents' build/test work and prompt processing.

## Symptoms → fix
- OOM / fails to load → model+context too big: smaller quant, smaller context, or fewer slots.
- Very slow generation → layers spilled to CPU (model didn't fit): shrink to fit, raise gpu_layers.
- "request exceeds context size" (400) → the prompt grew past the engine's ctx; trim history to fit
  (Shiba10G does this automatically) rather than enlarging ctx and risking OOM.
