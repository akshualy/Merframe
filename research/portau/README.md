# Portau research

`portau_move_adviser_report.pdf` is the report "The House Doesn't Always Win: A next-move adviser for Portau using neural network evaluation". It describes how the adviser in Merframe works, how its network was trained and how it was tested.

`172_c768_sp.pt` is the PyTorch checkpoint used for the 768/192 one-turn search experiments, with its main network having 1,321,010 parameters. The checkpoint also includes specialists, separate 512/128 networks for positions with one or two open card slots, where the width and parameter count in the report refer to the main network alone.

Merframe uses the 128/32 afterstate network (128/32-γ in the report) embedded in [wf-portau](../../crates/wf-portau/src/net.rs). The research network evaluates positions after the draw and requires a search to average over possible draws, making these not interchangeable.

To inspect the checkpoint from this directory, use Python with PyTorch installed:

```python
import torch

checkpoint = torch.load("172_c768_sp.pt", map_location="cpu", weights_only=True)
print(checkpoint["arch"])
for slots, expert in checkpoint["experts"].items():
    print(slots, expert["arch"])
```

SHA-256 of the original training checkpoint `172_c768_sp/teacher.pt` is `dc4dbd3ab0d51116a648c1f838407bffb3f0220ea8251e0c06b54721e478e365`.

The weights use the [project license](../../LICENSE) (GPL-3.0-or-later). Anyone planning to use any of these networks against another player is expected to inform them beforehand and receive their consent.
