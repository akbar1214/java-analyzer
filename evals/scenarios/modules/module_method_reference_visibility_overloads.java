//- /app/module-info.java
module m.app { requires m.core; }
//- /app/app/Main.java
package app;
class Main {
    static int inc(int x) { return x + 1; }
    static class Zero { Zero() {} }
    static class One { One(int n) {} }
    void f(core.api.Api api) {
        api.choose(String::length);
        api.choose(Main::inc);
        api.construct(Zero::new);
        api.construct(One::new);
    }
}
//- /core/module-info.java module:core
module m.core { exports core.api; }
//- /core/core/api/Api.java module:core
package core.api;
public class Api {
    public void choose(core.internal.Nullary f) {}
    public void choose(java.util.function.IntUnaryOperator f) {}
    public void choose(java.util.function.ToIntFunction<String> f) {}
    public void construct(core.internal.MakeTwo f) {}
    public void construct(java.util.function.Supplier<Object> f) {}
    public void construct(java.util.function.IntFunction<Object> f) {}
}
//- /core/core/internal/Nullary.java module:core
package core.internal;
public interface Nullary { int f(); }
//- /core/core/internal/MakeTwo.java module:core
package core.internal;
public interface MakeTwo { int make(int a, int b); }
//? module app core
//? module core
//? diag none
