package dev.velin.app;

import org.junit.Test;
import static org.junit.Assert.*;

public class UpdateInstallerTest {
    @Test public void onlyTheRequestedVersionOfThisAppCanBeStaged() {
        String app = "dev.velin.app";
        assertTrue(UpdateInstaller.matches(app, 11, "0.1.11", app, 12, "0.1.11"));
        assertFalse(UpdateInstaller.matches(app, 11, "0.1.11", app + ".debug", 12, "0.1.11"));
        assertFalse(UpdateInstaller.matches(app, 11, "0.1.11", app, 12, "0.1.12"));
        assertFalse(UpdateInstaller.matches(app, 11, "0.1.11", app, 12, null));
    }

    @Test public void rejectsReinstallsAndDowngradesEvenWithMatchingVersionNames() {
        String app = "dev.velin.app";
        assertFalse(UpdateInstaller.matches(app, 11, "0.1.11", app, 11, "0.1.11"));
        assertFalse(UpdateInstaller.matches(app, 11, "0.1.11", app, 10, "0.1.11"));
    }
}
