![wspr-modem, over a waterfall of WSPR signals](docs/banner.png)

# wspr-modem

This is a WSPR decoder and encoder written in Rust. Give it two minutes of audio from your receiver and it lists the stations it heard. Give it your
callsign, locator and power and it gives you the tones to transmit.

You can run it as a program or build it into your own project. It has an MIT license, so use it however you like.

## How well does it hear?

We put an Icom IC-7300MK2 on 40 meters for half an hour one evening and gave the same recordings to `wspr-modem` and to `wsprd`, the decoder inside WSJT-X.
`wspr-modem` decoded 144 messages and `wsprd` decoded 128. We did the same on 20 meters, where the band was closing, and got 40 and 38.

This is what two minutes of that 40 meter recording look like, with the stations it found:

![Two minutes of 40 meters with the callsigns of the decoded stations next to their signals](docs/off-air.png)

Look at the bright line near 1500 Hz. That is three stations sending on top of each other, and it decoded all three.

On the air you never know who was really there, so we also made test signals where we do know. The charts show how many messages each decoder
got as the signals get weaker, from right to left:

![Messages decoded at each signal level by wspr-modem and wsprd, for steady, drifting and fading signals](docs/results.png)

The biggest difference is with transmitters that drift, which many small beacons do. There it hears signals about 1.5 dB weaker than `wsprd` can.
With steady signals it is about half a dB, and with fast fading the two do equally well.

Last, we sent 620 made-up stations from a signal generator into an Icom IC-R8600 over a cable. `wspr-modem` got 573 of them and `wsprd` got 418.

All the numbers are in [results](docs/results.md), and you can read [how the decoder works](docs/how-it-works.md).

## Try it

Install [Rust](https://rustup.rs), download this repository and run

    cargo build --release

You will find the program in `target/release`.

### Receiving

Tune your radio to a WSPR frequency in USB, for example 14.0956 MHz, and record two minutes starting at an even minute. Save it as a WAV file with 12000 samples a second. Then

    wspr-modem recording.wav

prints a line for each station:

    recording.wav   -25   0.3  1480.0  0.0  <PJ4/K1ABC> FK52UD 37

From left to right you see the file, the signal to noise ratio in dB, how many seconds late the station started, its audio frequency, its drift in Hz per minute, and the message.

It can also listen all the time. Send it audio as 16 bit mono at 12000 samples a second and it decodes every two minutes, using your computer's clock:

    some-audio-source | wspr-modem -

Add `--json` if another program is going to read the output.

Most stations send the same message for hours, so the program remembers what it heard in the last 24 hours. That lets it pick up a known station when it is about 1.5 dB weaker. If you want every
message decoded from scratch, add `--no-memory`. That is how we made all the results on this page.

### Transmitting

    wspr-modem --tones "K1ABC FN42 37"

gives you the 162 tones of the message:

    3 3 0 0 2 0 0 0 1 0 2 0 1 3 1 2 2 2 1 0 0 3 2 3 1 3 3
    2 2 0 2 0 0 0 3 2 0 1 2 3 2 2 0 0 2 2 3 2 1 1 0 2 3 3
    2 1 0 2 2 1 3 2 1 2 2 2 0 3 3 0 3 0 3 0 1 2 1 0 2 1 2
    0 3 2 1 3 2 0 0 3 3 2 3 0 3 2 2 0 3 0 2 0 2 0 1 0 2 3
    0 2 1 1 1 2 3 3 0 2 3 1 2 1 2 2 2 1 3 3 2 0 0 0 0 1 0
    3 2 0 1 3 2 2 2 2 2 0 2 3 3 2 3 2 3 3 2 0 0 3 1 2 2 2

Start one second after an even minute and send each tone for 0.6827 seconds. Tone 0 is your base frequency, and each step up is 1.4648 Hz higher.
The whole message takes 110.6 seconds. A small clock chip like the Si5351 followed by a low-pass filter can do this.

If you have an SSB radio, you can make a WAV file and play it into the radio:

    wspr-modem --send out.wav "K1ABC FN42 37"

### In your own program

```rust
use wspr::decode::{decode, Config, Heard};

// two minutes of audio, 12000 samples a second
let spots = decode(&audio, &Config::default(), &Heard::default());
```

## What changed lately

Listening to real signals showed us a few things that our test signals had missed.

- Stations on the same frequency that start at the same moment are now decoded one by one.
- Stations with a clock that is off are found up to 8 seconds late. Before, the limit was 5.
- When a strong signal makes the receiver turn its gain down, the decoder follows. This gives more decodes on busy bands.
- Signal reports are now right for strong and fading signals too. They used to read 1 to 3 dB low.
- A narrow receiver filter, such as a 250 Hz CW filter, no longer upsets the noise measurement. Reports used to read 4 dB high with one, and stations near the edge of a narrower filter could be far off.

## Thanks

Joe Taylor K1JT invented WSPR, and he and Steve Franke K9AN wrote the decoder that everyone uses. This one is new code, written from public descriptions of the signal:

- [The WSPR Coding Process](http://www.g4jnt.com/WSPR_Coding_Process.pdf) by Andy Talbot G4JNT: packing, error correction, interleaving, sync pattern
- [WSPR 2.0 User's Guide](https://zaarc.org/WSPR_2.0_User.pdf) by Joe Taylor K1JT, appendix B: the signal, the kinds of messages, and a worked example that is one of the tests here
- [RFzero](https://rfzero.net/documentation/tools/wspr-hash-collision/): callsigns with their hash values, which are tests here too
- The hash is `lookup3` by Bob Jenkins, in the public domain
- Test messages from [WsprSharp](https://github.com/swharden/WsprSharp) by Scott Harden and [wspr](https://github.com/jhlywa/wspr) by Jeff Hlywa, both MIT

## What is next

More recordings from other bands and places, reports to WSPRnet, and transmitters whose drift changes along the way. If you try it, tell us what you hear.
