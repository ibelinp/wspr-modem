# Results in detail

Signal to noise is in 2500 Hz, as always with WSPR. 160 signals for each number, with random callsigns, times, frequencies and drifts.
The receiver is told nothing.

| Path | Decoded |
|---|---|
| Steady | 99% at -29 dB, 96% at -30, 77% at -31, 45% at -32, 6% at -33 |
| Steady, message heard before | 91% at -32 dB, 68% at -33, 35% at -34 |
| Slow fading, 0.2 Hz spread | 100% at -26 dB, 94% at -28, 49% at -30 |
| Fast fading, 1 Hz spread | 99% at -23 dB, 91% at -25, 54% at -27 |

No wrong message in these 2,240 signals.

## Next to the original decoder

`wsprd` from WSJT-X 2.7.0, run as a finished program at its normal settings on the same simulated recordings. 160 signals for each line, more
in the crowded ones. Neither decoder could use messages from earlier recordings.

| Recording | wspr-modem | wsprd |
|---|---|---|
| Steady, no drift, -30 dB | 95% | 96% |
| Steady, no drift, -31 dB | 84% | 66% |
| Steady, drift up to 1 Hz a minute, -30 dB | 96% | 59% |
| Steady, drift up to 1 Hz a minute, -31 dB | 87% | 19% |
| Slow fading, 0.2 Hz, -28 dB | 92% | 67% |
| Fast fading, 1 Hz, -23 dB | 98% | 98% |
| Fast fading, 1 Hz, -25 dB | 84% | 87% |
| 30 signals, steady | 96% | 81% |
| 30 signals, slight fading, 0.1 Hz | 91% | 76% |
| 60 signals, steady | 83% | 57% |
| 3 signals within 4 Hz, starting together, steady | 95% | 78% |
| 3 signals within 4 Hz, starting together, fading of 0.15 Hz | 79% | 57% |

With 160 signals a line is good to a few percent. So this decoder is ahead on signals that are very weak, drift or share the band with many others, and `wsprd`
is about even, or slightly ahead, when the signal fades fast. The deeper mode of `wsprd` (`-d -o 4`) gains up to 10 points in a crowd, and little elsewhere.

A crowded band, with signals from -30 to 0 dB at random places in the 200 Hz, by level from the weakest fifth to the strongest:

| Signals | Decoded |
|---|---|
| 30, steady | 86%, 96%, 100%, 100%, 100% |
| 30, slight fading, 0.1 Hz | 70%, 96%, 99%, 98%, 100% |
| 60, steady | 42%, 77%, 97%, 100%, 100% |

A hundred windows of pure noise gave no message either.

## Through a generator and a receiver

620 stations in 50 channels, sent at 14.1 MHz by an R&S SMCV100B through an attenuator into an Icom IC-R8600, all in one two-minute transmission.
Noise and fading were part of the file.

| Stations | wspr-modem | wsprd |
|---|---|---|
| 80, steady with drift, -30 dB | 95% | 54% |
| 80, steady with drift, -31 dB | 88% | 16% |
| 80, slow fading, 0.2 Hz, -28 dB | 94% | 66% |
| 80, fast fading, 1 Hz, -25 dB | 88% | 88% |
| 300, 30 to a channel, slight fading, -30 to 0 dB | 93% | 78% |
| Wrong messages | 0 | 1 |

`wspr-modem` got 569 of the 620, or 92%. Both instruments ran on one 10 MHz reference. With each on its own, an earlier version lost 12 points in the
-31 dB group: the weakest signals need a steady frequency.

## Off the air

Icom IC-7300MK2, USB, 2.8 kHz filter, on 23 December 2026 UTC. Both decoders got the same recordings and could not use messages from earlier ones.

| Band | Time, UTC | Recordings | wspr-modem | wsprd | wsprd `-d -o 4` | Only wspr-modem | Only wsprd |
|---|---|---|---|---|---|---|---|
| 40 m | 01:28 to 01:58 | 15 | 142 | 128 | 130 | 18 | 4 |
| 20 m | 02:00 to 02:30 | 15 | 39 | 38 | 37 | 2 | 1 |

The last two columns compare with the normal mode of `wsprd`. The first of these recordings also showed a fault, which was then repaired: stations on one frequency that start together were lost.
So the first 40 m recordings are not a fully independent test. The 20 m recordings were made after the repair.

## Time

Two minutes of audio with a few signals take half a second on an 18-core Mac, or about 2 seconds of work for a single core.
The 40 m recording with 12 stations took 0.8 seconds, or 5 seconds for a single core. With 30 to 60 stations it is one to two seconds.

The programs in `examples` repeat the simulated tests: `sensitivity`, `crowd`, `calibrate` and `changed`. `make_set` writes recordings for trying other decoders.
