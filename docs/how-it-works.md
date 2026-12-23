# How the decoder works

1. **Search.** Half of every WSPR signal is a known pattern. The decoder looks for it at every start time and frequency, and with every even drift up to 4 Hz a minute.
2. **Listen to several symbols at once.** The phase of a steady signal carries on from one symbol to the next. Judging 6 together gets more
   out of it than one at a time.
3. **Expect fading.** A signal that comes over many paths changes in strength and phase, sometimes within one symbol. Every symbol is cut into
   4 pieces, and the pieces are combined in the best way for fading of 0.2, 0.5, 1.2 and 3 Hz. The decoder tries these and the steady signal.
4. **Know the neighbors.** The known pattern also says which two of the four tones must be empty in every symbol. If something is there, another station
   is on the same frequency, and the decoder trusts what it hears less. The sync patterns of stations that start together also
   blur into one, so it then tries 25 places around that spot to find each of them.
5. **Find the message.** It builds up the message bit by bit and keeps the best 1500 beginnings, once from the front and once from the back.
6. **Is it right?** WSPR has no checksum, so a decoder can always come up with some message. This one works out the odds. It adds up the evidence from
   every symbol and holds it against the number of messages there could be. It takes a message only if the odds are better than 4000 to 1.
7. **Take it out and look again.** A decoded signal is subtracted, which uncovers weaker ones below it.

**Messages heard before.** Stations send the same message for hours. If a message was already heard in the last 24 hours, less evidence is needed to believe it again.
The gain is about 1.5 dB. If a station changes its power or locator, the decoder must not claim the old message, and in tests it never did.
For propagation studies you may want every reception to stand on its own. `--no-memory` does that.

Signal reports are accurate to a few tenths of a dB on a steady path. With fast fading they read 1 to 2 dB low.
