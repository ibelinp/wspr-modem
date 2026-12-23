![wspr-modem, an open WSPR decoder and encoder: a waterfall of 30 WSPR stations sharing 200 Hz, as received on the bench](docs/banner.png)

**A WSPR receiver and transmitter you can build into anything.** `wspr-modem` turns two minutes of receiver audio into a list of stations, and turns your
callsign into the tones to transmit. One small program with a library inside, written in Rust, under the MIT license.

- **Weak signals.** Decodes 96% of steady signals at -30 dB, and 84% at -31 dB.
- **Drifting transmitters.** Follows an even drift of up to 4 Hz a minute, as from a simple crystal oscillator.
- **Crowded bands.** Takes out each station it decodes and looks for weaker ones underneath, even on the same frequency.
- **Fading paths.** Has separate ways of listening for steady, slowly fading and fast fading signals.
- **Transmit.** Gives you the 162 tones, ready for a Si5351 or any clock chip.
- **Quick.** Under a second for two minutes of a busy band on an 18-core Mac.

## Results

![Share of messages decoded against signal level, for wspr-modem and wsprd, on steady, drifting and fast fading signals](docs/results.png)

200 simulated signals for each point, the same recordings for both. `wsprd` is the decoder in WSJT-X 2.7.0, at its normal settings. The fast fading signals drift as well.
`wspr-modem` gave no wrong message in these 5,200 signals, `wsprd` gave 3.

- On **drifting** signals `wspr-modem` hears about 1.5 dB deeper. At -31 dB it decodes 85%, `wsprd` 20%.
- On **steady** signals it is about half a dB deeper.
- On **fast fading** the two are about even.

### Off the air

![Two minutes of the 40 m WSPR band with the callsigns of the 12 stations decoded](docs/off-air.png)

One evening in December 2026 with an Icom IC-7300MK2, half an hour on each band:

| Messages decoded | wspr-modem | wsprd |
|---|---|---|
| 40 m, busy | **142** | 128 |
| 20 m, nearly closed | 39 | 38 |

On 40 m `wspr-modem` found 18 messages that `wsprd` missed, and `wsprd` found 4 that `wspr-modem` missed. Off the air nobody has the true list. Half of
the 18 were heard again in other recordings, the rest only once.

In the picture, three stations are on top of each other at 1502 Hz. All three are decoded.

### By cable

A signal generator sent 620 stations at once into an Icom IC-R8600, with noise, drift and fading. Here the true list is known.

| | wspr-modem | wsprd |
|---|---|---|
| Stations decoded, of 620 | **569** | 418 |
| Wrong messages | 0 | 1 |

The picture at the top is from that recording. It shows the best of its ten crowded channels, with all 30 stations decoded. Over all ten it was 93%.

[All results](docs/results.md)

## Get started

You need [Rust](https://rustup.rs).

    cargo build --release

The program is then in `target/release`.

### Receive

    wspr-modem recording.wav                 two minutes, starting at an even minute
    some-audio-source | wspr-modem -         live: 12000 Hz, 16 bits, mono

It prints a line for each station:

    recording.wav   -25   0.3  1480.0  0.0  <PJ4/K1ABC> FK52UD 37

That is the file or time, signal to noise in dB, seconds late, audio frequency in Hz, drift in Hz a minute, and the message. `--json` gives the same for
other programs, with the Doppler spread of the path. Prefixes, suffixes and 6-character locators all work.

Stations repeat the same message for hours, so a message heard in the last 24 hours needs less evidence to be believed again. That gains
about 1.5 dB. Use `--no-memory` if every reception has to stand on its own. All results on this page were made with `--no-memory`.

### Transmit

    wspr-modem --tones "K1ABC FN42 37"

    3 3 0 0 2 0 0 0 1 0 2 0 1 3 1 2 2 2 1 0 0 3 2 3 1 3 3
    2 2 0 2 0 0 0 3 2 0 1 2 3 2 2 0 0 2 2 3 2 1 1 0 2 3 3
    2 1 0 2 2 1 3 2 1 2 2 2 0 3 3 0 3 0 3 0 1 2 1 0 2 1 2
    0 3 2 1 3 2 0 0 3 3 2 3 0 3 2 2 0 3 0 2 0 2 0 1 0 2 3
    0 2 1 1 1 2 3 3 0 2 3 1 2 1 2 2 2 1 3 3 2 0 0 0 0 1 0
    3 2 0 1 3 2 2 2 2 2 0 2 3 3 2 3 2 3 3 2 0 0 3 1 2 2 2

Send these one after the other, starting one second after an even minute. Each number is one tone:

- **Frequency:** your base frequency + number x 1.4648 Hz
- **Length of a tone:** 0.6827 seconds, so all 162 take 110.6 seconds

A clock chip and a low-pass filter are enough, no mixer or linear amplifier. With an SSB radio, `wspr-modem --send out.wav "K1ABC FN42 37"` makes the audio instead.

### In your own program

```rust
use wspr::decode::{decode, Config, Heard};

// two minutes of audio, 12000 samples a second
let spots = decode(&audio, &Config::default(), &Heard::default());
```

## Why another one

Nearly every WSPR decoder is the original by Joe Taylor K1JT and Steve Franke K9AN, or built from its code. It is a fine decoder, and its license is the GPL.
This one was written from published descriptions of the signal, without using GPL source code, so it also fits where the GPL does not. It takes a different way to the same goal:
[how the decoder works](docs/how-it-works.md).

## Where the facts come from

- [The WSPR Coding Process](http://www.g4jnt.com/WSPR_Coding_Process.pdf) by Andy Talbot G4JNT: packing, error correction, interleaving, sync pattern
- [WSPR 2.0 User's Guide](https://zaarc.org/WSPR_2.0_User.pdf) by Joe Taylor K1JT, appendix B: the signal, the kinds of messages, and a worked example that is one of the tests here
- [RFzero](https://rfzero.net/documentation/tools/wspr-hash-collision/): callsigns with their hash values, which are tests here too
- The hash is `lookup3` by Bob Jenkins, in the public domain
- Test messages from [WsprSharp](https://github.com/swharden/WsprSharp) by Scott Harden and [wspr](https://github.com/jhlywa/wspr) by Jeff Hlywa, both MIT

No GPL source code was used. The number ranges for prefixes and suffixes are not in these documents and follow general knowledge of the protocol.
They were checked the other way round: `wsprd` from WSJT-X reads the signals made here correctly, with prefixes, suffixes and hashed callsigns.

## Next

- More recordings off the air, on other bands and at other places
- Reports to WSPRnet
- Drift that curves, as when an oscillator warms up

## License

MIT, see [LICENSE](LICENSE).
