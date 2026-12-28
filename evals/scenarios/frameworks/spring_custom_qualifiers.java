//- /org/springframework/stereotype/Component.java lib:spring
package org.springframework.stereotype;
public @interface Component { String value() default ""; }
//- /org/springframework/stereotype/Service.java lib:spring
package org.springframework.stereotype;
@Component
public @interface Service { String value() default ""; }
//- /org/springframework/stereotype/Controller.java lib:spring
package org.springframework.stereotype;
@Component
public @interface Controller { String value() default ""; }
//- /org/springframework/context/annotation/Configuration.java lib:spring
package org.springframework.context.annotation;
public @interface Configuration { String value() default ""; }
//- /org/springframework/context/annotation/Bean.java lib:spring
package org.springframework.context.annotation;
public @interface Bean { String[] value() default {}; String[] name() default {}; }
//- /org/springframework/context/annotation/Primary.java lib:spring
package org.springframework.context.annotation;
public @interface Primary {}
//- /org/springframework/beans/factory/annotation/Autowired.java lib:spring
package org.springframework.beans.factory.annotation;
public @interface Autowired { boolean required() default true; }
//- /org/springframework/beans/factory/annotation/Qualifier.java lib:spring
package org.springframework.beans.factory.annotation;
public @interface Qualifier { String value() default ""; }
//- /q/Fast.java
package q;
import java.lang.annotation.*;
import org.springframework.beans.factory.annotation.Qualifier;
@Qualifier @Retention(RetentionPolicy.RUNTIME) @Target({ElementType.TYPE,ElementType.FIELD,ElementType.PARAMETER,ElementType.METHOD}) public @interface Fast {}
//- /q/Region.java
package q;
import java.lang.annotation.*;
import org.springframework.beans.factory.annotation.Qualifier;
@Qualifier @Retention(RetentionPolicy.RUNTIME) @Target({ElementType.TYPE,ElementType.FIELD,ElementType.PARAMETER,ElementType.METHOD}) public @interface Region { String value(); String tier() default "std"; }
//- /q/Zone.java
package q;
import java.lang.annotation.*;
import org.springframework.beans.factory.annotation.Qualifier;
@Qualifier @Retention(RetentionPolicy.RUNTIME) @Target({ElementType.TYPE,ElementType.FIELD,ElementType.PARAMETER,ElementType.METHOD}) public @interface Zone { String value(); }
//- /fake/Fast.java
package fake;
import java.lang.annotation.*;
@Retention(RetentionPolicy.RUNTIME) @Target({ElementType.TYPE,ElementType.FIELD,ElementType.PARAMETER,ElementType.METHOD}) public @interface Fast {}
//- /p/Beans.java
package p;
import q.*;
import org.springframework.stereotype.Component;
import org.springframework.context.annotation.*;
interface Service { String id(); }
@Component @Fast @Region("east") class /*@eastBean*/East implements Service { public String id(){return "east";} }
@Component @Fast @Region(value="east",tier="premium") class /*@premiumBean*/Premium implements Service { public String id(){return "premium";} }
@Component @Region("west") @fake.Fast class /*@westBean*/West implements Service { public String id(){return "west";} }
@Component @Fast @Region("south") @Primary class /*@southBean*/South implements Service { public String id(){return "south";} }
@Configuration class Config {
 @Bean @Fast @Region("north") Service /*@northBean*/northFactory(){return ()->"north";}
 @Bean("nameOnly") Service /*@nameBean*/unmarked(){return ()->"nameOnly";}
 @Bean @Zone("explicit") Service /*@zoneBean*/zoneFactory(){return ()->"zone";}
}
//- /p/Consumer.java
package p;
import q.*;
import java.util.*;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.stereotype.Component;
@Component class Consumer {
 @Autowired @Fast Service /*@fastPoint*/fast;
 @Autowired @Region("east") Service /*@eastPoint*/east;
 @Autowired @Region(value="east",tier="premium") Service /*@premiumPoint*/premium;
 @Autowired @Region("north") Service /*@factoryPoint*/fromFactory;
 @Autowired @Fast Service[] /*@listPoint*/fastList;
 @Autowired @Fast @Region("east") Service /*@andPoint*/multipleQualifiers;
 @Autowired @Zone("nameOnly") Service /*@namePoint*/nameFallback;
 @Autowired @Zone("explicit") Service /*@zonePoint*/explicitZone;
 @Autowired @fake.Fast Service /*@fakePoint*/fakeIgnored;
 final Service constructor;
 Consumer(@Region("west") Service /*@ctorPoint*/constructor){this.constructor=constructor;}
}
//? impl fastPoint -> southBean
//? impl eastPoint -> eastBean
//? impl premiumPoint -> premiumBean
//? impl factoryPoint -> northBean
//? impl listPoint -> eastBean premiumBean southBean northBean
//? impl andPoint -> eastBean
//? impl namePoint -> nameBean
//? impl zonePoint -> zoneBean
//? impl fakePoint -> southBean
//? impl ctorPoint -> westBean
//? diag none
