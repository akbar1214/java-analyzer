//- /org/springframework/web/bind/annotation/RequestMapping.java
package org.springframework.web.bind.annotation;
public @interface RequestMapping { String[] value() default {}; String[] path() default {}; }
//- /org/springframework/web/bind/annotation/GetMapping.java
package org.springframework.web.bind.annotation;
public @interface GetMapping { String[] value() default {}; String[] path() default {}; }
//- /org/springframework/web/bind/annotation/RestController.java
package org.springframework.web.bind.annotation;
public @interface RestController {}
//- /org/springframework/cloud/openfeign/FeignClient.java
package org.springframework.cloud.openfeign;
public @interface FeignClient { String value() default ""; String name() default ""; String path() default ""; String url() default ""; }
//- /alpha/Shared.java
package alpha;
import org.springframework.web.bind.annotation.*;
@RequestMapping("/identity/alpha")
public interface Shared {
    @GetMapping("/value") String /*@alphaApi*/value();
}
//- /beta/Shared.java
package beta;
import org.springframework.web.bind.annotation.*;
@RequestMapping("/identity/beta")
public interface Shared {
    @GetMapping("/value") String /*@betaApi*/value();
}
//- /plain/Shared.java
package plain;
public interface Shared { String value(); }
//- /controllers/AlphaController.java
package controllers;
import alpha.Shared;
import org.springframework.web.bind.annotation.RestController;
@RestController
public class AlphaController implements Shared {
    @Override public String /*@alphaHandler*/value() { return "alpha"; }
}
//- /controllers/BetaController.java
package controllers;
import beta.Shared;
import org.springframework.web.bind.annotation.RestController;
@RestController
public class BetaController implements Shared {
    @Override public String /*@betaHandler*/value() { return "beta"; }
}
//- /controllers/PlainController.java
package controllers;
import plain.Shared;
import org.springframework.web.bind.annotation.RestController;
@RestController
public class PlainController implements Shared {
    @Override public String value() { return "plain"; }
}
//- /clients/AlphaClient.java
package clients;
import alpha.Shared;
import org.springframework.cloud.openfeign.FeignClient;
@FeignClient("alpha-service") public interface AlphaClient extends Shared {}
//- /clients/BetaClient.java
package clients;
import org.springframework.cloud.openfeign.FeignClient;
@FeignClient("beta-service") public interface BetaClient extends beta.Shared {}
//- /clients/Calls.java
package clients;
public class Calls {
    public String a(AlphaClient client) { return client./*@alphaCall*/value(); }
    public String b(BetaClient client) { return client./*@betaCall*/value(); }
}
//- /alpha/Base.java
package alpha;
import org.springframework.web.bind.annotation.GetMapping;
public abstract class Base { @GetMapping("/alpha-base") public String /*@alphaBase*/base() { return "a"; } }
//- /beta/Base.java
package beta;
import org.springframework.web.bind.annotation.GetMapping;
public abstract class Base { @GetMapping("/beta-base") public String /*@betaBase*/base() { return "b"; } }
//- /controllers/AlphaChild.java
package controllers;
import alpha.Base;
import org.springframework.web.bind.annotation.*;
@RestController @RequestMapping("/identity/child-a") public class AlphaChild extends Base {}
//- /controllers/BetaChild.java
package controllers;
import beta.Base;
import org.springframework.web.bind.annotation.*;
@RestController @RequestMapping("/identity/child-b") public class BetaChild extends Base {}
//- /controllers/Base.java
package controllers;
import org.springframework.web.bind.annotation.*;
@RestController @RequestMapping("/identity/same-name") public class Base extends alpha.Base {}
//? symbol "/identity/alpha" "GET /identity/alpha/value" alphaHandler
//? symbol "/identity/beta" "GET /identity/beta/value" betaHandler
//? refs alphaHandler = alphaApi alphaCall
//? refs betaHandler = betaApi betaCall
//? symbol "/identity/child-a" "GET /identity/child-a/alpha-base" alphaBase
//? symbol "/identity/child-b" "GET /identity/child-b/beta-base" betaBase
//? symbol "/identity/same-name" "GET /identity/same-name/alpha-base" alphaBase
//? diag none
