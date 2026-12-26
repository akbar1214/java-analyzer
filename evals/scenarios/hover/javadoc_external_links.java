/**
 * Read <a href="https://example.org/guide">the guide</a>.
 * See {@link Widget} and {@link #refresh() reload}.
 * <ul><li>See <a href='https://example.org/list?x=1&amp;y=2'>the list</a>.</li></ul>
 * @see <a href="https://example.org/reference">reference</a>
 */
public class /*@demo*/Demo {
    public void refresh() {}
}

class Widget {}
//? hover demo ~ "[the guide](<https://example.org/guide>)"
//? hover demo ~ "- See [the list](<https://example.org/list?x=1&amp;y=2>)."
//? hover demo ~ "- [reference](<https://example.org/reference>)"
//? hover demo ~ "See `Widget` and `reload`."
