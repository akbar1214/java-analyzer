class Main {
    static class R implements AutoCloseable {
        public void close() {}
    }

    final R field = new R();

    void finalDeclared() throws Exception {
        final R r = new R();
        try (r) { }
    }

    void neverAssigned() throws Exception {
        R r = new R();
        try (r) { r.close(); }
    }

    void freshDeclaration() throws Exception {
        try (R r = new R()) { r.close(); }
        try (R a = new R(); a) { }
    }

    // 字段形式的资源没有 effectively final 的要求
    void fieldResource() throws Exception {
        try (field) { }
    }

    // 资源拿的是 r 的副本，之后重新赋值 r 是合法的
    void copiedResourceReassignedAfter() throws Exception {
        R r = new R();
        try (R x = r) { }
        r = new R();
        r = new R();
        r.close();
    }

    void deadAssignment() throws Exception {
        R r = new R();
        if (false) { r = new R(); }
        try (r) { }
    }

    void blankLocalAssignedOnce() throws Exception {
        R r;
        r = new R();
        try (r) { }
    }
}

//? diag none
