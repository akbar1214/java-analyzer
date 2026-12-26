class DeclarationSafety {
    int splitDims(){int /*@splitDims*/a[]=new int[]{1};return a[0];}
    int joinDims(){int /*@joinDims*/a[];a=new int[]{2};return a[0];}
    boolean splitConstant(){final String /*@splitConstant*/s="a";return (s+"b")=="ab";}
    boolean joinConstant(){final String /*@joinConstant*/s;s="a";return (s+"b")=="ab";}
    int switchConstant(int n){final int /*@switchConstant*/label=1;switch(n){case label:return 1;default:return 0;}}
    int compute(){return 3;}
    int runtimeSplit(){final int /*@runtimeSplit*/x=compute();return x;}
    int runtimeJoin(){final int /*@runtimeJoin*/x;x=compute();return x;}
    int commentJoin(){int /*@commentJoin*/x; /* retain this */ x=1;return x;}
}
//? assist split_declaration splitDims ; has "int a[];"
//? assist join_declaration joinDims ; has "int a[] = new int[]{2};"
//? noassist split_declaration splitConstant
//? noassist join_declaration joinConstant
//? noassist split_declaration switchConstant
//? assist split_declaration runtimeSplit ; has "final int x;"
//? assist join_declaration runtimeJoin ; has "final int x = compute();"
//? noassist join_declaration commentJoin
