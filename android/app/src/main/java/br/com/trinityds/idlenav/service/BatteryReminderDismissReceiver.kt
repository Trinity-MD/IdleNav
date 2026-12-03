package br.com.trinityds.idlenav.service

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import br.com.trinityds.idlenav.IdleNavApplication

class BatteryReminderDismissReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        val app = context.applicationContext as? IdleNavApplication
        if (app != null) {
            val repo = app.configRepository
            val current = repo.load()
            repo.save(current.copy(batteryReminderDismissed = true))
        }
        NotificationHelper.cancelBatteryWarning(context)
    }
}
