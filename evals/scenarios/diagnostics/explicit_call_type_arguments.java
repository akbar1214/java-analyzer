class ExplicitCallTypeArguments {
    static class B { <T extends Number> B(T x) {} }
    static class Z { <T extends Number> Z() {} }
    static class N { /*@nDecl*/N(int x) {} }
    static class C<T> { <U extends T> C(U x) {} }
    static class Raw<T> {
        <U extends Number> Raw(U x) {}
        <U extends Number> void m(U x) {}
        static <U extends Number> void s() {}
    }
    static <T extends Number> void zero() {}
    static <T extends Number> T id(T a) { return a; }
    static <T> void one(T a) {}
    static <T extends Number> void varargs(T... xs) {}
    static void /*@plainDecl*/plain() {}
    static <T> T pick(T x) { return x; }
    static String /*@pickDecl*/pick(String x) { return x; }
    void x(Raw raw) {
        B good = new <Integer>B(1);
        B good2 = new <Number>B(1);
        B bad1 = new <String>/*@bad1*/B(1);
        B bad2 = new <String>/*@bad2*/B("a");
        B bad3 = new <Integer>/*@bad3*/B("a");
        B bad4 = new <Integer,Long>/*@bad4*/B(1);
        Z bad5 = new <String>/*@bad5*/Z();
        Z good3 = new <Number>Z();
        C<Number> good4 = new <Integer>C<Number>(1);
        C<Number> bad6 = new <String>/*@bad6*/C<Number>("a");
        C<Number> bad7 = new <String>/*@bad7*/C<Number>(null);
        N n = new <String>/*@nCall*/N(1);
        ExplicitCallTypeArguments.<String>/*@bad8*/zero();
        ExplicitCallTypeArguments.<String>/*@bad9*/id("a");
        ExplicitCallTypeArguments.<Integer,Long>/*@bad10*/one(1);
        ExplicitCallTypeArguments.<String>/*@bad11*/varargs();
        ExplicitCallTypeArguments.<String>/*@bad12*/varargs((String[])null);
        ExplicitCallTypeArguments.<String>/*@plainCall*/plain();
        String picked = ExplicitCallTypeArguments.<Integer,Long>/*@pickCall*/pick("x");
        raw.<String>m(1);
        raw.<Integer, Long>m(1);
        new <String>Raw(1);
        new <Integer, Long>Raw(1);
        Raw.<String>/*@bad13*/s();
        Raw.<Integer>s();
    }
}
//? diag argument-mismatch bad1
//? diag argument-mismatch bad2
//? diag argument-mismatch bad3
//? diag argument-mismatch bad4
//? diag argument-mismatch bad5
//? diag argument-mismatch bad6
//? diag argument-mismatch bad7
//? diag argument-mismatch bad8
//? diag argument-mismatch bad9
//? diag argument-mismatch bad10
//? diag argument-mismatch bad11
//? diag argument-mismatch bad12
//? diag argument-mismatch bad13
//? def nCall -> nDecl
//? def plainCall -> plainDecl
//? def pickCall -> pickDecl
//? diag exact
