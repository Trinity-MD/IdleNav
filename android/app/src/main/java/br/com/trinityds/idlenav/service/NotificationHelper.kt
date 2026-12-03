package br.com.trinityds.idlenav.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import br.com.trinityds.idlenav.R
import br.com.trinityds.idlenav.ui.MainActivity

object NotificationHelper {
    private const val ALERT_CHANNEL_ID = "idlenav_alerts"
    private const val BATTERY_NOTIF_ID = 4301
    private const val CRASH_NOTIF_BASE_ID = 4400

    const val EXTRA_FOCUS_ACCOUNT_ID = "extra_focus_account_id"

    private fun ensureAlertChannel(context: Context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            if (nm.getNotificationChannel(ALERT_CHANNEL_ID) == null) {
                val ch = NotificationChannel(
                    ALERT_CHANNEL_ID,
                    "Alertas de Sessão & Bateria",
                    NotificationManager.IMPORTANCE_HIGH
                ).apply {
                    description = "Avisa imediatamente se uma aba for encerrada pelo Android ou precisar liberar bateria."
                }
                nm.createNotificationChannel(ch)
            }
        }
    }

    /**
     * Immediate alert when GeckoView's content process for an account is killed/crashed by Android
     * and automatically reconstructed, so the user can tap right back to resume farm (e.g., press Play).
     */
    fun notifyProcessRecovered(context: Context, accountId: String, accountName: String) {
        ensureAlertChannel(context)
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

        val openIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra(EXTRA_FOCUS_ACCOUNT_ID, accountId)
        }
        val openPending = PendingIntent.getActivity(
            context,
            accountId.hashCode(),
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val notif = Notification.Builder(context, ALERT_CHANNEL_ID)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle("Aba reconstruída: $accountName")
            .setContentText("O Android encerrou o processo em 2º plano. Toque para retomar seu farm.")
            .setStyle(
                Notification.BigTextStyle().bigText(
                    "O Android encerrou o processo da conta \"$accountName\" em segundo plano e o IdleNav acabou de reconstruir a página. Toque aqui para abrir e retomar o farm imediatamente."
                )
            )
            .setAutoCancel(true)
            .setContentIntent(openPending)
            .build()

        nm.notify(CRASH_NOTIF_BASE_ID + (accountId.hashCode() and 0xFF), notif)
    }

    fun notifyBatteryOptimizationWarning(context: Context) {
        ensureAlertChannel(context)
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

        val settingsIntent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
            data = Uri.parse("package:${context.packageName}")
            flags = Intent.FLAG_ACTIVITY_NEW_TASK
        }
        val settingsPending = PendingIntent.getActivity(
            context,
            4302,
            settingsIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val dismissIntent = Intent(context, BatteryReminderDismissReceiver::class.java)
        val dismissPending = PendingIntent.getBroadcast(
            context,
            4303,
            dismissIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val notif = Notification.Builder(context, ALERT_CHANNEL_ID)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle("Bateria restrita no 2º plano")
            .setContentText("O Android pode suspender suas contas. Ative Bateria → Sem restrições.")
            .setStyle(
                Notification.BigTextStyle().bigText(
                    "Seu IdleNav está rodando em segundo plano com a otimização de bateria ativada. Para evitar tela branca ou suspensão pelo sistema, abra Configurações → Bateria → Sem restrições."
                )
            )
            .setAutoCancel(true)
            .setContentIntent(settingsPending)
            .addAction(Notification.Action.Builder(null, "Configurar bateria", settingsPending).build())
            .addAction(Notification.Action.Builder(null, "Não lembrar mais", dismissPending).build())
            .build()

        nm.notify(BATTERY_NOTIF_ID, notif)
    }

    fun cancelBatteryWarning(context: Context) {
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.cancel(BATTERY_NOTIF_ID)
    }
}
