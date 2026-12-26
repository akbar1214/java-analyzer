/**
 * Use {@code List<String>} instead of a raw list.
 * Example: {@code a`b} and {@code &lt;}.
 */
class Example {
    void use() {
        /*@type*/Example e = new Example();
    }
}
//? hover type ~ "`List<String>`"
//? hover type ~ "``a`b``"
//? hover type ~ "`&lt;`"
