# How the decoder works

A WSPR signal is 162 tones, one after the other, each with one of four frequencies. Half of what the tones carry is a pattern that is the same for every station.
The other half is the message, with extra bits that repair errors.

1. **Search.** The decoder looks for the fixed pattern at every frequency, at every start time up to 8 seconds late, and with every steady drift up to 4 Hz a minute.
2. **Measure the noise.** It does this for every moment and every part of the band, using only the places where nobody is sending. If your receiver turns its gain down because of
   a strong signal nearby, the decoder follows. What a narrow filter has cut away is left out.
3. **Listen to several tones together.** The phase of a steady signal runs on from one tone to the next, so 6 tones judged together tell more than 6 judged alone.
4. **Allow for fading.** A signal that arrives over many paths changes in strength and phase, sometimes within one tone. The decoder cuts every tone into 4 pieces and
   combines them in the best way for a steady signal and for fading of 0.2, 0.5, 1.2 and 3 Hz.
5. **Watch for neighbors.** The fixed pattern also tells which two of the four tones should be empty. If there is something in them, another station is on the same
   frequency, and the decoder trusts what it hears less. Stations that start together look like one station somewhere in the middle, so it tries 25 places around that
   spot to find each of them.
6. **Find the message.** It builds up the message bit by bit and keeps the 1500 best beginnings, once from the front and once from the back.
7. **Decide if it is real.** A WSPR message has no checksum, so noise can look like a message too. The decoder adds up the evidence from every tone and
   weighs it against the number of messages that are possible. It reports a message when the odds are better than 4000 to 1, and asks for more in a crowd.
8. **Take it out and look again.** Each decoded signal is subtracted from the recording, which uncovers weaker ones below it. This is done up to three times.

## Messages heard before

Most stations send the same message for hours. When a message was heard in the last 24 hours, the decoder needs less evidence to believe it again, which
gains about 1.5 dB. If a station changes its power or locator, the new message has to win. In 160 tests with a changed message it always did. For propagation studies you
may want each reception to stand on its own, and `--no-memory` does that.

## Signal reports

The signal to noise ratio is in 2500 Hz, as usual for WSPR. On test signals it is right to within 0.6 dB on average, at levels from -28 to -10 dB and with fading up to 1 Hz.
`--json` also gives the Doppler spread of the path, as the nearest of 0, 0.2, 0.5, 1.2 and 3 Hz.
