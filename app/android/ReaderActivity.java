package org.openjwl.reader;

import android.app.Dialog;
import android.app.NativeActivity;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;
import android.widget.MediaController;
import android.widget.Toast;
import android.widget.VideoView;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;

public final class ReaderActivity extends NativeActivity {
    private static final int PICK = 42;
    private volatile CompletableFuture<String> pending;
    private Set<String> extensions;

    public String importOne(String types) { return select(types, false); }
    public String importMany(String types) { return select(types, true); }

    // Rust invokes this on a blocking worker, never the Android UI thread.
    private synchronized String select(String types, boolean multiple) {
        CompletableFuture<String> result = new CompletableFuture<>();
        pending = result;
        extensions = new HashSet<>(Arrays.asList(types.split(",")));
        runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
                .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple);
            try { startActivityForResult(intent, PICK); }
            catch (RuntimeException e) { result.complete(""); }
        });
        try { return result.get(); }
        catch (Exception e) { return ""; }
        finally { pending = null; }
    }

    @Override protected void onDestroy() {
        CompletableFuture<String> result = pending;
        if (result != null) result.complete("");
        super.onDestroy();
    }

    @Override protected void onActivityResult(int request, int code, Intent data) {
        super.onActivityResult(request, code, data);
        CompletableFuture<String> result = pending;
        if (request != PICK || result == null) return;
        if (code != RESULT_OK || data == null) { result.complete(""); return; }
        new Thread(() -> {
            List<String> paths = new ArrayList<>();
            try {
                if (data.getClipData() == null) paths.add(copy(data.getData()));
                else for (int i=0; i<data.getClipData().getItemCount(); i++)
                    paths.add(copy(data.getClipData().getItemAt(i).getUri()));
            } catch (Exception e) { notice("Could not import file. Check its type and available space."); }
            finally { result.complete(String.join("\n", paths)); }
        }).start();
    }

    private String copy(Uri uri) throws IOException {
        if (uri == null || !"content".equals(uri.getScheme())) throw new IOException();
        String name;
        try (Cursor cursor = getContentResolver().query(uri,
                new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (cursor == null || !cursor.moveToFirst()) throw new IOException();
            name = new File(cursor.getString(0)).getName().replaceAll("[\\r\\n]", "_");
        }
        int dot = name.lastIndexOf('.');
        if (dot < 1 || !extensions.contains(name.substring(dot+1).toLowerCase(Locale.ROOT)))
            throw new IOException();
        File folder = new File(getFilesDir(), "imports/" + UUID.randomUUID());
        if (!folder.mkdirs()) throw new IOException();
        File path = new File(folder, name);
        try (InputStream input = getContentResolver().openInputStream(uri);
             OutputStream output = new FileOutputStream(path)) {
            byte[] buf = new byte[65536];
            for (int n; (n=input.read(buf))!=-1;) output.write(buf,0,n);
        } catch (IOException e) { path.delete(); throw e; }
        return path.getAbsolutePath();
    }

    private void notice(String message) {
        runOnUiThread(() -> Toast.makeText(this, message, Toast.LENGTH_LONG).show());
    }

    public String viewItem(String value) {
        Uri uri = Uri.parse(value);
        boolean remote = "https".equalsIgnoreCase(uri.getScheme());
        if (!remote && !new File(value).isFile()) return "Unsupported link or missing file";
        runOnUiThread(() -> {
            try {
                if (remote && !uri.getPath().toLowerCase(Locale.ROOT).matches(".*\\.(mp4|mp3|m4a|m4v|webm|m3u8|ogg|wav|flac|opus)$")) {
                    startActivity(new Intent(Intent.ACTION_VIEW, uri));
                    return;
                }
                Dialog dialog = new Dialog(this, android.R.style.Theme_Material_NoActionBar_Fullscreen);
                VideoView video = new VideoView(this);
                dialog.setContentView(video);
                dialog.setOnDismissListener(d -> video.stopPlayback());
                video.setMediaController(new MediaController(this));
                video.setOnErrorListener((v,a,b) -> {
                    notice("Android could not play this media.");
                    dialog.dismiss();
                    return true;
                });
                dialog.show();
                video.setVideoURI(remote ? uri : Uri.fromFile(new File(value)));
                video.start();
            } catch (RuntimeException e) { notice("Could not open this item."); }
        });
        return "";
    }
}
