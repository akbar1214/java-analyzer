class RawOuter<T> {
    class Inner { <U extends Number> Inner(U x) {} }
    class Middle {
        class Deep { <U extends Number> Deep(U x) {} }
    }
    static class Static { <U extends Number> Static(U x) {} }
    void typed() {
        new <String>/*@bad1*/Inner(1);
        new <Integer,Long>/*@bad2*/Inner(1);
        new <String>/*@bad3*/Static(1);
        new <Integer>Inner(1);
    }
    static void test(RawOuter raw, RawOuter<String> typed, RawOuter.Middle middle, RawOuter<String>.Middle typedMiddle) {
        raw.new <String>Inner(1);
        raw.new <Integer,Long>Inner(1);
        typed.new <Integer>Inner(1);
        typed.new <String>/*@bad4*/Inner(1);
        middle.new <String>Deep(1);
        typedMiddle.new <String>/*@bad5*/Deep(1);
    }
}
class RawSub extends RawOuter {
    void f() {
        new <String>Inner(1);
        new <Integer,Long>Inner(1);
    }
}
class TypedSub extends RawOuter<String> {
    void f() {
        new <String>/*@bad6*/Inner(1);
    }
}
//? diag argument-mismatch bad1
//? diag argument-mismatch bad2
//? diag argument-mismatch bad3
//? diag argument-mismatch bad4
//? diag argument-mismatch bad5
//? diag argument-mismatch bad6
//? diag exact
