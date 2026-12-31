package dev.velin.app;

import android.content.SharedPreferences;
import org.junit.Test;
import java.lang.reflect.Proxy;
import static org.junit.Assert.*;

public class DeviceOfferTest {
    // Match Android's memory-first behavior even when commit returns false.
    private static final class Store {
        Boolean memory, disk, pending;
        boolean writable = true;

        SharedPreferences preferences() {
            return (SharedPreferences) Proxy.newProxyInstance(getClass().getClassLoader(),
                    new Class<?>[] { SharedPreferences.class, SharedPreferences.Editor.class },
                    (proxy, method, args) -> {
                        if (args != null) assertEquals("offerDismissed", args[0]);
                        return switch (method.getName()) {
                            case "getBoolean" -> memory == null ? args[1] : memory;
                            case "edit" -> proxy;
                            case "putBoolean" -> { pending = (Boolean) args[1]; yield proxy; }
                            case "remove" -> { pending = null; yield proxy; }
                            case "commit" -> {
                                memory = pending;
                                if (writable) disk = memory;
                                yield writable;
                            }
                            default -> throw new AssertionError(method.getName());
                        };
                    });
        }
    }

    @Test public void preferencePersistsLocallyAfterSuccessfulCommit() {
        Store local = new Store();
        assertFalse(DeviceOffer.dismissed(local.preferences()));
        assertTrue(DeviceOffer.dismiss(local.preferences()));
        assertEquals(Boolean.TRUE, local.disk);
        local.memory = local.disk;
        assertTrue(DeviceOffer.dismissed(local.preferences()));
        assertFalse(DeviceOffer.dismissed(new Store().preferences()));
    }

    @Test public void failedCommitDoesNotHideTheOfferAndCanBeRetried() {
        Store local = new Store();
        local.writable = false;
        assertFalse(DeviceOffer.dismiss(local.preferences()));
        assertFalse(DeviceOffer.dismissed(local.preferences()));
        assertNull(local.disk);
        local.writable = true;
        assertTrue(DeviceOffer.dismiss(local.preferences()));
        local.writable = false;
        assertFalse(DeviceOffer.dismiss(local.preferences()));
        assertTrue(DeviceOffer.dismissed(local.preferences()));
        assertEquals(Boolean.TRUE, local.disk);
    }
}
