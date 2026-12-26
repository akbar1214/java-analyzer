class ExistingCall {
    int /*@first*/old(String x) { return 1; }
    int target(Object x) { return 2; }
    int run() { return target("x"); }
}
class RenamedCall {
    int /*@second*/old(Object x) { return 1; }
    int target(String x) { return 2; }
    int run() { return old("x"); }
}
class AmbiguousCall {
    int /*@third*/old(String x) { return 1; }
    int target(Integer x) { return 2; }
    int run() { return target(null); }
}
//? rename first target ; fails
//? rename second target ; fails
//? rename third target ; fails

class Qualified {
    int /*@qualified*/old(String s) { return 1; }
    int target(Object o) { return 2; }
}
class QualifiedCaller {
    int f(Qualified a) { return a.target("x"); }
}
class LocalArgument {
    int /*@local*/old(String s) { return 1; }
    int target(Object o) { return 2; }
    int run(String s) { return target(s); }
}
class PrimitiveCall {
    int /*@primitive*/old(int n) { return 1; }
    int target(long n) { return 2; }
    int run() { return target(1); }
}
class SafeOverloads {
    int /*@safe*/old(String s) { return 1; }
    int target(int n) { return 2; }
    int run() { return old("x") + target(1); }
}
class SafeSpecific {
    int /*@safeSpecific*/old(Object o) { return 1; }
    int target(String s) { return 2; }
    int run() { return old(new Object()) + target("x"); }
}
class SafeBoxing {
    int /*@safeBoxing*/old(Integer n) { return 1; }
    int target(long n) { return 2; }
    int run() { return target(1); }
}
//? rename qualified target ; fails
//? rename local target ; fails
//? rename primitive target ; fails
//? rename safe target ; has "target(\"x\") + target(1)"
//? rename safeSpecific target ; has "target(new Object()) + target(\"x\")"
//? rename safeBoxing target ; has "int target(Integer n)"

class MultiAmbiguous {
    int /*@multiAmbiguous*/old(String s) { return 1; }
    int target(Object o) { return 2; }
    int target(Integer n) { return 3; }
    int run() { return target(null); }
}
class PrivateAlternative {
    private int /*@privateAlternative*/old(String s) { return 1; }
    public int target(Object o) { return 2; }
}
class PrivateCaller {
    int f(PrivateAlternative a) { return a.target("x"); }
}
class UnchangedOverload {
    int /*@unchangedOverload*/old(Object o) { return 1; }
    int old(String s) { return 2; }
    int target(Integer n) { return 3; }
    int run() { return old("x") * 10 + old(new Object()); }
}
class StaticCapture {
    static int /*@staticCapture*/old(String s) { return 1; }
    static int target(Object o) { return 2; }
    int run() { return StaticCapture.target("x"); }
}
class MultiSafe {
    int /*@multiSafe*/old(Object o) { return 1; }
    int target(String s) { return 2; }
    int target(Integer n) { return 3; }
    int run() { return target("x"); }
}
//? rename multiAmbiguous target ; fails
//? rename privateAlternative target ; has "private int target(String s)"
//? rename unchangedOverload target ; has "old(\"x\") * 10 + target(new Object())"
//? rename staticCapture target ; fails
//? rename multiSafe target ; has "int target(Object o)"
