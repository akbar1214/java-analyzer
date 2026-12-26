class Main {
    String get() { return "x"; }
    void f(String s) {
        "literal"/*@a*/.toString();
        (new String("x"))/*@b*/.toString();
        for (int i=0; i<1; (new String("x"))/*@c*/.toString()) { i++; }
        new String("x")/*@d*/.toString();
        s/*@f*/.toString();
        new /*@g*/String(s);
        new /*@h*/String(get());
        for (int i=0; i<1; s/*@i*/.toString()) { i++; }
        String folded = new /*@j*/String("x") + "y";
        int val = (new String("x"))/*@e*/.toString().length();
    }
}
//? noassist fix_redundancy a
//? noassist fix_redundancy b
//? noassist fix_redundancy c
//? assist fix_redundancy d ; has "new String(\"x\");"
//? assist fix_redundancy e ; has "int val = (new String(\"x\")).length();"
//? noassist fix_redundancy f
//? noassist fix_redundancy g
//? assist fix_redundancy h ; has "        get();"
//? noassist fix_redundancy i
//? noassist fix_redundancy j
