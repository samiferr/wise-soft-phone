package com.wise.softphone;

import android.Manifest;
import android.app.AlertDialog;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.view.Window;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsControllerCompat;

import com.google.androidgamesdk.GameActivity;


public final class WiseActivity extends GameActivity {
    private static final int MICROPHONE = 1;

    static { System.loadLibrary("softphone"); }

    @Override protected void onCreate(Bundle state) {
        // Draw edge to edge. The app reads the system bar and cutout insets itself.
        WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
        super.onCreate(state);
        Window window = getWindow();
        window.setStatusBarColor(Color.TRANSPARENT);
        window.setNavigationBarColor(Color.TRANSPARENT);
        if (Build.VERSION.SDK_INT >= 29) {
            window.setNavigationBarContrastEnforced(false);
            window.setStatusBarContrastEnforced(false);
        }
        ((WiseApplication) getApplication()).attach(this);
        if (state == null && checkSelfPermission(Manifest.permission.RECORD_AUDIO)
                != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, MICROPHONE);
        }
    }

    @Override protected void onDestroy() {
        ((WiseApplication) getApplication()).detach(this);
        super.onDestroy();
    }

    /** Dark icons on a light screen, light icons on a dark screen. UI thread only. */
    void applySystemBars(boolean dark) {
        WindowInsetsControllerCompat controller =
            WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
        controller.setAppearanceLightStatusBars(!dark);
        controller.setAppearanceLightNavigationBars(!dark);
    }

    @Override public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        if (request == MICROPHONE && results.length > 0 && results[0] != PackageManager.PERMISSION_GRANTED) {
            new AlertDialog.Builder(this).setTitle("Microphone access")
                .setMessage("To send your voice on calls, allow microphone access in Android app settings.")
                .setPositiveButton(android.R.string.ok, null).show();
        }
    }

}
