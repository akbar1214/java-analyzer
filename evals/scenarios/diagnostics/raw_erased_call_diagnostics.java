import java.util.List;
class RawErasedCallDiagnostics {
    static class A<T> { <U extends Number> A(U x) {} }
    static class V<T> { <U extends Number> V(U... xs) {} }
    static class R<T extends Number> {
        <U extends Number> void a(U x) {}
        <U extends Number> void b(List<U> xs) {}
        void c(T x) {}
        <U extends Number> void e(U... xs) {}
    }
    void test(R raw) {
        new <Integer,Long>/*@ctor1*/A("x");
        new <String>/*@ctor2*/V("x");
        raw.<Integer,Long>/*@method1*/a("x");
        raw.<Integer,Long>/*@method2*/b(1);
        raw./*@method3*/c(List.of(1));
        raw./*@method4*/e("x");
        new <Integer,Long>A(1);
        new <String>V(1, 2);
        raw.<Integer,Long>a(1);
        raw.<String>b(List.of("x"));
        raw.<String>c(1);
        raw.<Integer,Long>e(1, 2.0);
    }
}
//? diag argument-mismatch ctor1
//? diag argument-mismatch ctor2
//? diag argument-mismatch method1
//? diag argument-mismatch method2
//? diag argument-mismatch method3
//? diag argument-mismatch method4
//? diag exact
