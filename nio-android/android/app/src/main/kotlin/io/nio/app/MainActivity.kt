package io.nio.app

import android.content.Intent
import android.os.Bundle
import androidx.appcompat.app.AppCompatActivity
import android.Manifest
import android.content.pm.PackageManager
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import android.widget.TextView
import android.widget.Button
import android.widget.Toast

import android.widget.ListView
import android.widget.ArrayAdapter
import android.widget.ScrollView

class MainActivity : AppCompatActivity() {
    private var otpAttempts = 0
    private val MAX_ATTEMPTS = 5
    private val syncLogs = mutableListOf<String>()
    private val syncedFiles = mutableListOf<String>()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        val otpText = findViewById<TextView>(R.id.otp_display)
        val deviceIdText = findViewById<TextView>(R.id.device_id_display)
        val startBtn = findViewById<Button>(R.id.btn_start)
        val logView = findViewById<TextView>(R.id.log_view)
        val filesListView = findViewById<ListView>(R.id.files_list)

        // Setup File List Adapter
        val adapter = ArrayAdapter(this, android.R.layout.simple_list_item_1, syncedFiles)
        filesListView.adapter = adapter

        // جلب الـ OTP من Rust
        val currentOtp = NioCore.getOtp()
        otpText.text = currentOtp
        
        // معرف الجهاز الافتراضي
        deviceIdText.text = "ID: nioc_node_android_hub"

        startBtn.setOnClickListener {
            if (otpAttempts >= MAX_ATTEMPTS) {
                Toast.makeText(this, "Security Lock: Too many failed attempts", Toast.LENGTH_LONG).show()
                return@setOnClickListener
            }
            
            // Request Notification Permission for Android 13+
            if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.TIRAMISU) {
                if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                    ActivityCompat.requestPermissions(this, arrayOf(Manifest.permission.POST_NOTIFICATIONS), 101)
                }
            }

            val intent = Intent(this, NioService::class.java)
            ContextCompat.startForegroundService(this, intent)
            Toast.makeText(this, "Sync Started", Toast.LENGTH_SHORT).show()
            
            addLog("Service Started - Deep Sync Active")
        }
    }

    private fun addLog(message: String) {
        val timestamp = java.text.SimpleDateFormat("HH:mm:ss", java.util.Locale.getDefault()).format(java.util.Date())
        syncLogs.add("[$timestamp] $message")
        findViewById<TextView>(R.id.log_view).text = syncLogs.joinToString("\n")
    }

    private fun updateFileList(files: List<String>) {
        syncedFiles.clear()
        syncedFiles.addAll(files)
        // Notify adapter on UI thread
        runOnUiThread {
            (findViewById<ListView>(R.id.files_list).adapter as ArrayAdapter<*>).notifyDataSetChanged()
        }
    }

    // منطق التحقق من الـ OTP (يتم استدعاؤه عند محاولة اقتران جديدة)
    fun verifyPairing(inputOtp: String, actualOtp: String) {
        if (inputOtp != actualOtp) {
            otpAttempts++
            if (otpAttempts >= MAX_ATTEMPTS) {
                lockPairing()
            }
        }
    }

    private fun lockPairing() {
        // تنفيذ منطق الغلق الأمني (Section 11)
        Toast.makeText(this, "Pairing LOCKED for security", Toast.LENGTH_SHORT).show()
    }
}
