import java.util.List;

class Main {
    private int counts/*@c1*/[];
    private int a, b[];
    private static final String SENTINEL = new String();

    String names()/*@c2*/[] {
        return new String[0];
    }

    void params(String args/*@c3*/[], String... rest) {
        int grid/*@c4*/[][] = new int[2][2];
        int[] fine = new int[1];
        System.out.println(args.length + rest.length + grid.length + fine.length + counts.length + a + b.length);
    }

    String strings(String s, Object o, List<String> list, int n) {
        String t = s/*@t1*/.toString();
        int plain = "text"/*@t4*/.toString().length();
        String known = new /*@s9*/String("text")/*@t5*/.toString();
        String converted = "object=" + new Object()/*@t6*/.toString();
        String constantTrap = "x"/*@t7*/.toString() + "y";
        int preserveComment = "a"/*@t8*/. /* keep */ toString().length();
        int spaced = "b"/*@t9*/. toString().length();
        String dynamic = new Object()/*@t10*/.toString() + s;
        String u = "o=" + o/*@t2*/.toString();
        String v = o/*@t3*/.toString() + s;
        String w = o.toString() + list.toString();
        String x = n + o.toString();
        String y = super.toString();
        String z = new /*@s1*/String("literal");
        String e = new /*@s2*/String();
        String copy = new /*@s4*/String(s);
        int uncertain = new /*@s5*/String(s).length();
        boolean empty = new /*@s6*/String().isEmpty();
        String mayEscape = new /*@s7*/String("x").trim();
        boolean preserveConstructorComment = new /*@s8*/ /* keep */ String().isEmpty();
        int len = new /*@s3*/String(s + t).length();
        String chars = new String(new char[] {'a'});
        return SENTINEL + t + u + v + w + x + y + z + e + len + chars;
    }
}
//? diag c-style-array c1
//? diag c-style-array c2
//? diag c-style-array c3
//? diag c-style-array c4
//? diag only c-style-array
//? diag redundant-to-string t1
//? diag redundant-to-string t2
//? diag redundant-to-string t3
//? diag redundant-to-string t4
//? diag redundant-to-string t5
//? diag redundant-to-string t6
//? diag redundant-to-string t9
//? diag redundant-to-string t10
//? diag only redundant-to-string
//? diag redundant-string-constructor s1
//? diag redundant-string-constructor s2
//? diag redundant-string-constructor s3
//? diag redundant-string-constructor s4
//? diag redundant-string-constructor s5
//? diag redundant-string-constructor s6
//? diag redundant-string-constructor s7
//? diag redundant-string-constructor s9
//? diag only redundant-string-constructor
//? assist fix_redundancy c1 ; has "private int[] counts;"
//? assist fix_redundancy c2 ; has "String[] names() {"
//? assist fix_redundancy c3 ; has "void params(String[] args, String... rest)"
//? assist fix_redundancy c4 ; has "int[][] grid = new int[2][2];"
//? assist fix_redundancy t1 ; has "String t = s;"
//? assist fix_redundancy t2 ; has "String u = \"o=\" + o;"
//? assist fix_redundancy t3 ; has "String v = o + s;"
//? noassist fix_redundancy t7
//? noassist fix_redundancy t8
//? assist fix_redundancy t10 ; has "String dynamic = new Object() + s;"
//? assist fix_redundancy s1 ; has "String z = \"literal\";"
//? assist fix_redundancy s2 ; has "String e = \"\";"
//? assist fix_redundancy s4 ; has "String copy = s;"
//? assist fix_redundancy s5 ; has "int uncertain = s.length();"
//? assist fix_redundancy s7 ; has "String mayEscape = \"x\".trim();"
//? noassist fix_redundancy s8
//? assist fix_redundancy t4 ; has "int plain = \"text\".length();"
//? assist fix_redundancy t5 ; has "String known = new String(\"text\");"
//? assist fix_redundancy t9 ; has "int spaced = \"b\".length();"
//? assist fix_redundancy t6 ; has "String converted = \"object=\" + new Object();"
//? assist fix_redundancy s6 ; has "boolean empty = \"\".isEmpty();"
//? assist fix_redundancy s3 ; has "int len = (s + t).length();"
