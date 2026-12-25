import java.util.*;
class RawCtorErasure {
    static class R<T> {
        <U extends Number> R(List<U> values) {}
    }
    static class A<T> {
        <U extends Number> A(U value) {}
    }
    static class D<T> {
        D(List<T> values) {}
    }
    static void f() {
        new <String>R(List.of("x"));
        new R(List.of("x"));
        new D(List.of("x"));
        new <String>A(1);
    }
}
//? diag exact
