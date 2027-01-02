package dev.litelink.android.ui.files

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CloudUpload
import androidx.compose.material.icons.rounded.ContentPasteOff
import androidx.compose.material.icons.rounded.UploadFile
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.litelink.android.ClipboardItem
import dev.litelink.android.PairedPc
import dev.litelink.android.TransferProgress
import dev.litelink.android.ui.common.AiryCard
import dev.litelink.android.ui.common.TransferProgressCard

@Composable
fun FilesScreen(
    paired: PairedPc?,
    activeTransfer: TransferProgress?,
    clipboardHistory: List<ClipboardItem>,
    onPickFile: () -> Unit,
    onPushClipboard: () -> Unit,
    onGoConnect: () -> Unit,
    onCopyClip: (String) -> Unit,
    onClearClip: () -> Unit,
    onCancelTransfer: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    var showClearDialog by remember { mutableStateOf(false) }

    if (showClearDialog) {
        val count = clipboardHistory.size
        AlertDialog(
            onDismissRequest = { showClearDialog = false },
            title = { Text("Clear Clipboard History?") },
            text = {
                Text(
                    "This removes $count saved clipboard ${if (count == 1) "item" else "items"} from LiteLink history on this phone."
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        showClearDialog = false
                        onClearClip()
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = cs.error,
                        contentColor = cs.onError
                    )
                ) {
                    Text("Clear")
                }
            },
            dismissButton = {
                TextButton(onClick = { showClearDialog = false }) {
                    Text("Cancel")
                }
            }
        )
    }

    activeTransfer?.let { TransferProgressCard(it, onCancel = onCancelTransfer) }

    AiryCard(cornerRadius = 20.dp) {
        Column(Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Icon(Icons.Rounded.CloudUpload, contentDescription = null, tint = cs.primary, modifier = Modifier.size(32.dp))
            Text("Send Files to PC", fontSize = 18.sp, fontWeight = FontWeight.Bold, color = cs.onSurface)
            Text(
                "Files stream directly over Wi-Fi with minimal memory usage. Incoming files from your PC save automatically to Downloads/LiteLink.",
                fontSize = 13.sp,
                color = cs.onSurfaceVariant
            )
            if (paired != null) {
                Button(
                    onClick = onPickFile,
                    shape = RoundedCornerShape(99.dp),
                    modifier = Modifier.fillMaxWidth().height(48.dp)
                ) {
                    Icon(Icons.Rounded.UploadFile, contentDescription = null)
                    Spacer(Modifier.width(8.dp))
                    Text("Pick & Send to ${paired.displayName}")
                }
            } else {
                FilledTonalButton(
                    onClick = onGoConnect,
                    shape = RoundedCornerShape(99.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text("Connect a PC First")
                }
            }
        }
    }

    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text("Clipboard History", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onBackground)
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            if (paired != null) {
                TextButton(onClick = onPushClipboard) { Text("Push Now") }
            }
            if (clipboardHistory.isNotEmpty()) {
                TextButton(onClick = { showClearDialog = true }) { Text("Clear") }
            }
        }
    }

    if (clipboardHistory.isEmpty()) {
        AiryCard(cornerRadius = 18.dp) {
            Column(
                Modifier.padding(20.dp).fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Icon(
                    Icons.Rounded.ContentPasteOff,
                    contentDescription = null,
                    tint = cs.onSurfaceVariant,
                    modifier = Modifier.size(28.dp)
                )
                Text("No clipboard history yet", fontWeight = FontWeight.SemiBold, color = cs.onSurface, fontSize = 14.sp)
                Text(
                    "Synced clipboard items between your phone and PC will appear here.",
                    color = cs.onSurfaceVariant,
                    fontSize = 12.5.sp
                )
            }
        }
    } else {
        clipboardHistory.forEach { item ->
            AiryCard(cornerRadius = 16.dp) {
                Row(
                    Modifier.padding(14.dp).fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(item.source, fontSize = 11.sp, color = cs.primary, fontWeight = FontWeight.SemiBold)
                        Text(item.text.take(160), fontSize = 13.sp, color = cs.onSurface)
                    }
                    TextButton(onClick = { onCopyClip(item.text) }) { Text("Copy") }
                }
            }
        }
    }
}
