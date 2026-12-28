//? level 21
class Parent {
    Parent(Object x) {}
    class Inherited {}
    static class Nested {}
}

class Child extends Parent {
    class Own {}
    Child() { super(new /*@direct*/Inherited()); }
    Child(int x) { super(new /*@type_qualified*/Parent.Inherited()); }
    Child(long x) { super(new /*@anonymous_inherited*/Inherited() {}); }
    Child(double x) { super(new /*@anonymous_own*/Own() {}); }
    Child(Child other) { super(other.new Own() {}); }
    Child(Parent other) { super(other.new Inherited() {}); }
    Child(boolean x) { super(new Nested()); }
}

class Outer extends Parent {
    Outer() { super(null); }
    class Current extends Parent {
        Current() { super(new /*@closest*/Inherited()); }
        Current(int x) { super(Outer.this.new Inherited()); }
    }
    class Different {
        Different() { this(new Inherited()); }
        Different(Object o) {}
    }
    class DifferentAnonymous extends Parent {
        DifferentAnonymous() { super(Outer.this.new Inherited() {}); }
    }
}

class SeparateOuter {
    class Other {}
    class Current extends Parent {
        Current() { super(new Other() {}); }
    }
}
//? diag constructor-prologue direct
//? diag constructor-prologue type_qualified
//? diag constructor-prologue anonymous_inherited
//? diag constructor-prologue anonymous_own
//? diag constructor-prologue closest
//? diag exact
