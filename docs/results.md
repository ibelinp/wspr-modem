# Results

These are all the measurements behind the front page, made with the current version. Signal to noise is in 2500 Hz, as usual for WSPR. `wsprd` is the decoder from WSJT-X 2.7.0 at its normal
settings. Both decoders got the same recordings, and neither could use messages from earlier ones.

## On the air

Icom IC-7300MK2 in USB with a 2.8 kHz filter, 23 December 2026 UTC, 15 recordings of two minutes on each band.

| Band | Time, UTC | wspr-modem | wsprd | Found only by wspr-modem | Found only by wsprd |
|---|---|---|---|---|---|
| 40 m | 01:28 to 01:58 | 144 | 128 | 18 | 2 |
| 20 m | 02:00 to 02:30 | 40 | 38 | 2 | 0 |

The deeper mode of `wsprd` (`-d -o 4`) decoded 130 and 37.

Of the 18 messages that only `wspr-modem` found on 40 m, 10 were heard again in another recording and 8 were heard once. We used these recordings to find and repair faults in
`wspr-modem`, so a fresh set would be a fairer test. That is planned.

The signal reports of the two agree on average to within half a dB. Single stations differ by about 1 dB.

## From a signal generator

An R&S SMCV100B sent 620 stations at 14.1 MHz through an attenuator into an Icom IC-R8600, in 50 channels and in one two-minute transmission. The noise and the
fading were part of the signal, and both instruments ran on the same 10 MHz reference.

| Stations | wspr-modem | wsprd |
|---|---|---|
| 80 steady with drift, -30 dB | 98% | 54% |
| 80 steady with drift, -31 dB | 85% | 16% |
| 80 with slow fading, 0.2 Hz, -28 dB | 94% | 66% |
| 80 with fast fading, 1 Hz, -25 dB | 89% | 88% |
| 300 with slight fading, 30 in each channel, -30 to 0 dB | 94% | 78% |
| All 620 | 573 stations | 418 stations |
| Wrong messages | 0 | 1 |

## Simulated signals

Callsigns, times, frequencies and drifts are random. Each line has 160 signals or more, which makes it good to a few percent.

| Recording | wspr-modem | wsprd |
|---|---|---|
| Steady, no drift, -30 dB | 96% | 96% |
| Steady, no drift, -31 dB | 84% | 66% |
| Drift up to 1 Hz a minute, -30 dB | 96% | 59% |
| Drift up to 1 Hz a minute, -31 dB | 86% | 19% |
| Slow fading, 0.2 Hz, -28 dB | 91% | 67% |
| Fast fading, 1 Hz, -23 dB | 98% | 98% |
| Fast fading, 1 Hz, -25 dB | 86% | 87% |
| 30 signals, steady | 96% | 81% |
| 30 signals, slight fading, 0.1 Hz | 90% | 76% |
| 60 signals, steady | 83% | 57% |
| 3 signals within 4 Hz that start together, steady | 95% | 78% |
| 3 signals within 4 Hz that start together, fading of 0.15 Hz | 79% | 57% |

How `wspr-modem` does as the signal gets weaker, with drift up to 1 Hz a minute:

| Path | Decoded |
|---|---|
| Steady | 99% at -29 dB, 96% at -30, 76% at -31, 44% at -32, 7% at -33 |
| Steady, message heard before | 91% at -32 dB, 66% at -33, 34% at -34 |
| Slow fading, 0.2 Hz | 99% at -26 dB, 93% at -28, 49% at -30 |
| Fast fading, 1 Hz | 99% at -23 dB, 91% at -25, 54% at -27 |

And in a full band, with signals from -30 to 0 dB, from the weakest fifth to the strongest:

| Signals | Decoded |
|---|---|
| 30, steady | 86%, 97%, 100%, 100%, 100% |
| 30, slight fading, 0.1 Hz | 69%, 96%, 99%, 99%, 100% |
| 60, steady | 41%, 77%, 97%, 100%, 100% |

In the comparison `wspr-modem` gave one wrong message, `000AAA AG96 0`, made of what was left of a strong station in a band with 60 of them. It now refuses that callsign, and the same recordings
give no wrong message any more. All other tests here gave none, and neither did a hundred recordings of pure noise. `wsprd` gave two wrong messages in the comparison.

## Speed

Two minutes of audio with a few signals take about half a second on an 18-core Mac, or 2 seconds of work for a single core. A busy 40 meter recording takes a little over a second.

## Do it yourself

The simulated tests are in `examples`: `sensitivity`, `crowd`, `calibrate` and `changed`. `make_set` writes recordings for trying other decoders.
