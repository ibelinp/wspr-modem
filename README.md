# wspr-modem

An independent WSPR modem in Rust, under the MIT license. It decodes, and it makes the signal to transmit.

Nearly every WSPR decoder is the original one by Joe Taylor K1JT and Steve Franke K9AN, or built from its code, which is under the GPL. That
is a fine decoder. This one was written from scratch, from published descriptions of the signal, so that it can also be used where the GPL does not fit.
It takes a different way to the same goal.

**It has not been tried on recordings off the air yet.** So far it was tested with computed signals, and with the same kind of signals sent by cable
from a signal generator to a shortwave receiver.

## Use it

    cargo build --release

    wspr-modem recording.wav                       two minutes, starting at an even minute
    some-audio-source | wspr-modem -               live, 12000 Hz, 16 bits, mono
    wspr-modem --send out.wav "K1ABC FN42 37"      the sound to transmit, two minutes long
    wspr-modem --tones "K1ABC FN42 37"             the 162 tones, for a clock chip such as the Si5351

    recording.wav   -25   0.3  1480.0  0.0  <PJ4/K1ABC> FK52UD 37

The columns are the time or file, signal to noise in dB, seconds late, audio frequency, drift in Hz a minute, and the message. `--json`
gives the same for programs, and the Doppler spread of the path as well, to the nearest of 0, 0.2, 0.5, 1.2 and 3 Hz. All three kinds of WSPR messages are decoded, with prefixes, suffixes and 6-character locators.

As a library: `wspr::decode::decode(&audio, &Config::default(), &heard)`.

## How well it works

Signal to noise is in 2500 Hz, as always with WSPR. 160 signals for each number, with random callsigns, times, frequencies and drifts.
The receiver is told nothing.

| Path | Decoded |
|---|---|
| Steady | 99% at -29 dB, 96% at -30, 77% at -31, 45% at -32, 6% at -33 |
| Steady, message heard before | 91% at -32 dB, 68% at -33, 35% at -34 |
| Slow fading, 0.2 Hz spread | 100% at -26 dB, 94% at -28, 49% at -30 |
| Fast fading, 1 Hz spread | 96% at -23 dB, 90% at -25, 53% at -27 |

No wrong message in these 2,240 signals.

### Next to the original decoder

`wsprd` from WSJT-X 2.7.0, run as a finished program at its normal settings on the same simulated recordings. 160 signals for each line, more
in the crowded ones. Neither decoder could use messages from earlier recordings.

| Recording | wspr-modem | wsprd |
|---|---|---|
| Steady, no drift, -30 dB | 95% | 96% |
| Steady, no drift, -31 dB | 84% | 66% |
| Steady, drift up to 1 Hz a minute, -30 dB | 96% | 59% |
| Steady, drift up to 1 Hz a minute, -31 dB | 87% | 19% |
| Slow fading, 0.2 Hz, -28 dB | 92% | 67% |
| Fast fading, 1 Hz, -23 dB | 96% | 98% |
| Fast fading, 1 Hz, -25 dB | 82% | 87% |
| 30 signals, steady | 96% | 81% |
| 30 signals, slight fading, 0.1 Hz | 89% | 76% |
| 60 signals, steady | 82% | 57% |

With 160 signals a line is good to a few percent. So this decoder is ahead on signals that are very weak, drift or share the band with many others, and `wsprd`
is about even, or slightly ahead, when the signal fades fast. The deeper mode of `wsprd` (`-d -o 4`) gains up to 10 points in a crowd, and little elsewhere.
Recordings off the air may come out differently.

A crowded band, with signals from -30 to 0 dB at random places in the 200 Hz, by level from the weakest fifth to the strongest:

| Signals | Decoded |
|---|---|
| 30, steady | 77%, 97%, 100%, 100%, 100% |
| 30, slight fading, 0.1 Hz | 67%, 96%, 98%, 97%, 99% |
| 60, steady | 33%, 75%, 97%, 100%, 100% |

A hundred windows of pure noise gave no message either.

### Through a generator and a receiver

620 stations in 50 channels, sent at 14.1 MHz by an R&S SMCV100B through an attenuator into an Icom IC-R8600, all in one two-minute transmission.
Noise and fading were part of the file.

| Stations | wspr-modem | wsprd |
|---|---|---|
| 80, steady with drift, -30 dB | 95% | 56% |
| 80, steady with drift, -31 dB | 76% | 19% |
| 80, slow fading, 0.2 Hz, -28 dB | 91% | 65% |
| 80, fast fading, 1 Hz, -25 dB | 86% | 84% |
| 300, 30 to a channel, slight fading, -30 to 0 dB | 92% | 79% |

Neither gave a wrong message. Decoded straight from the file, without the instruments, `wspr-modem` got 92% of all 620 instead of 90%.

Two minutes of audio with a few signals take half a second on an 18-core Mac, or about 2 seconds of work for a single core. A crowded band takes longer.

The programs in `examples` repeat all of this: `sensitivity`, `crowd`, `calibrate` and `changed`. `make_set` writes recordings for trying other decoders.

## How it works

1. **Search.** Half of every WSPR signal is a known pattern. The decoder looks for it at every start time and frequency, and with every even drift up to 4 Hz a minute.
2. **Listen to several symbols at once.** The phase of a steady signal carries on from one symbol to the next. Judging 6 together gets more
   out of it than one at a time.
3. **Expect fading.** A signal that comes over many paths changes in strength and phase, sometimes within one symbol. Every symbol is cut into
   4 pieces, and the pieces are combined in the best way for fading of 0.2, 0.5, 1.2 and 3 Hz. The decoder tries these and the steady signal.
4. **Know the neighbors.** The known pattern also says which two of the four tones must be empty in every symbol. If something is there, another station
   is on the same frequency, and the decoder trusts what it hears less.
5. **Find the message.** It builds up the message bit by bit and keeps the best 1500 beginnings, once from the front and once from the back.
6. **Is it right?** WSPR has no checksum, so a decoder can always come up with some message. This one works out the odds. It adds up the evidence from
   every symbol and holds it against the number of messages there could be. It takes a message only if the odds are better than 4000 to 1.
7. **Take it out and look again.** A decoded signal is subtracted, which uncovers weaker ones below it.

**Messages heard before.** Stations send the same message for hours. If a message was already heard in the last 24 hours, less evidence is needed to believe it again.
The gain is about 1.5 dB. If a station changes its power or locator, the decoder must not claim the old message, and in tests it never did.
For propagation studies you may want every reception to stand on its own. `--no-memory` does that.

Signal reports are accurate to a few tenths of a dB on a steady path. With fast fading they read 1 to 2 dB low.

## Where the facts come from

- [The WSPR Coding Process](http://www.g4jnt.com/WSPR_Coding_Process.pdf) by Andy Talbot G4JNT: packing, error correction, interleaving, sync pattern
- [WSPR 2.0 User's Guide](https://zaarc.org/WSPR_2.0_User.pdf) by Joe Taylor K1JT, appendix B: the signal, the kinds of messages, and a worked example that is one of the tests here
- [RFzero](https://rfzero.net/documentation/tools/wspr-hash-collision/): callsigns with their hash values, which are tests here too
- The hash is `lookup3` by Bob Jenkins, in the public domain
- Test messages from [WsprSharp](https://github.com/swharden/WsprSharp) by Scott Harden and [wspr](https://github.com/jhlywa/wspr) by Jeff Hlywa, both MIT

No GPL source code was used. The number ranges for prefixes and suffixes are not in these documents and follow general knowledge of the protocol.
They were checked the other way round: `wsprd` from WSJT-X reads the signals made here correctly, with prefixes, suffixes and hashed callsigns.

## Not done yet

- Recordings off the air
- Drift that curves, as when an oscillator warms up. Trying it for every signal cost more than it gained
- Reporting to WSPRnet
