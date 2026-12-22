# LayerAnvil 0.8.12 · Build 08M

- **What changed** — Discover and the [Bambuddy companion](https://github.com/yes2danny/bambuddy/blob/codex/layeranvil-handoff/LAYERANVIL.md) keep the selected MakerWorld profile through setup and login. The 3MF inspector separates project, object and part settings, highlights support restrictions and warns about conflicting nozzle sizes.
- **Why** — Signing in could lose a selection. A default could also hide a different support choice on the actual part. A review should leave the project and printer untouched.
- **How** — The companion checks the selected model, instance and profile again before requesting a file. LayerAnvil reads selected metadata and skips geometry. Large uploads use an automatically deleted temporary file. The optional Windows launcher manages only the installed local companion.
- **Tuning knobs** — Two concurrent reviews, 64 MiB per project, 1 MiB per settings file, 2 MiB in-memory threshold, 256 KiB chunks and a 15 second idle timeout. The companion listens on 127.0.0.1 port 18483.
- **Known follow-ups** — Validate an authenticated download, actual tool assignments and the sliced preview with the owner. The same profile ID can refer to an updated file. Remote phone access and printer controls remain outside this preview.

## Try it on Windows

1. Extract the Windows preview. For local checks alone, open LayerAnvil.exe and select Discover. No account is needed.
2. For online reviews, install the separate 08M companion once using its guide above. Leave Docker Desktop running and open **Start LayerAnvil Discover.cmd**. The launcher can start the installed container and still opens Discover if it is unavailable.
3. Paste the full profile link and choose **Check link**. Continue to Bambuddy, enable a local login during setup and sign in. Choose **Resolve** to retrieve the listing. Verify the selected profile, then review the X2D nozzles, plate, filament slots and supports in the slicer before printing.
4. Press Ctrl+C in the console to exit. This stops the companion if the launcher started it. **Stop Bambuddy.cmd** also stops it after an abrupt exit. Both preserve its data.

## Review benchmark

The same Windows PC ran `python -m tools.benchmark_discover --rounds 15` against both builds. These are medians of three batches per build, alternating the order. Timings cover the local HTTP round trip. Separate runs measure peak Python allocations during the request. The synthetic 3MF contains uncompressed placeholder geometry. These figures exclude browser and system memory, disk caching and slicing.

| Upload | 08L time | 08M time | 08L peak | 08M peak |
| --- | ---: | ---: | ---: | ---: |
| 1 MiB | 1.06 ms | 1.18 ms | 1.04 MiB | 1.04 MiB |
| 32 MiB | 21.84 ms | 18.61 ms | 32.04 MiB | 0.30 MiB |

The large upload used about 99% less traced memory. Timing varied across runs. An earlier seven-round check of the 32 MiB upload took 9.60 ms on 08L and 18.28 ms on the preview. Temporary storage can cost time on some systems.
