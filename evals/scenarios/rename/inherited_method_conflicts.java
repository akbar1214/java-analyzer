class FinalBase { final void target(String s) {} }
class FinalChild extends FinalBase {
    void /*@finalChild*/original(String s) {}
}

class GenericBase<T> { final void target(T t) {} }
class GenericChild extends GenericBase<String> {
    void /*@genericChild*/original(String s) {}
}

class Parent { public void /*@parent*/original(int n) {} }
class Child extends Parent { private void target(int n) {} }

class GenericParent<T> { public void /*@genericParent*/original(T t) {} }
class GenericDescendant extends GenericParent<String> { private void target(String s) {} }

class JdkChild { String /*@jdkMethod*/original() { return ""; } }

class StaticBase { static void target(int n) {} }
class StaticChild extends StaticBase {
    void /*@staticChild*/original(int n) {}
}

class ExistingBase { int target(int n) { return 1; } }
class ExistingChild extends ExistingBase {
    int /*@dispatch*/original(int n) { return 2; }
}

interface Root { void /*@root*/original(String s); }
class Impl implements Root { public void original(String s) {} }
class ImplChild extends Impl { private void target(String s) {} }

class OverloadBase { void target(int n) {} }
class OverloadChild extends OverloadBase {
    void /*@overload*/original(String s) {}
}

class PrivateBase { private void target(int n) {} }
class PrivateChild extends PrivateBase {
    void /*@privateMethod*/original(int n) {}
}
//? rename finalChild target ; fails
//? rename genericChild target ; fails
//? rename parent target ; fails
//? rename genericParent target ; fails
//? rename jdkMethod getClass ; fails
//? rename staticChild target ; fails
//? rename dispatch target ; fails
//? rename root target ; fails
//? rename overload target ; has "void target(String s)"
//? rename privateMethod target ; has "void target(int n)"
