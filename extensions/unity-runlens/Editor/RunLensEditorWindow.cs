using System.Threading.Tasks;
using UnityEditor;
using UnityEngine;

namespace RunLens.Editor
{
    public class RunLensEditorWindow : EditorWindow
    {
        private global::RunLens.RunLensClient _client;
        private global::RunLens.RunLensSession _session;
        private global::RunLens.RunLensSessionInfo[] _sessions = System.Array.Empty<global::RunLens.RunLensSessionInfo>();
        private Vector2 _scroll;
        private bool _connecting;

        [MenuItem("Window/RunLens/Session Manager")]
        public static void Open()
        {
            var w = GetWindow<RunLensEditorWindow>("RunLens");
            w.minSize = new Vector2(350, 250);
            w.Show();
        }

        void OnEnable()
        {
            _client = new global::RunLens.RunLensClient();
            _session = new global::RunLens.RunLensSession(_client);
            _ = TryConnectAsync();
        }

        async Task TryConnectAsync()
        {
            _connecting = true;
            Repaint();
            try
            {
                await _client.ConnectAsync();
                await RefreshSessionsAsync();
            }
            catch { }
            _connecting = false;
            Repaint();
        }

        async Task RefreshSessionsAsync()
        {
            if (!_client.IsConnected) return;
            _sessions = await _session.ListSessionsAsync();
            Repaint();
        }

        void OnGUI()
        {
            if (_connecting)
            {
                EditorGUILayout.LabelField("Connecting to RunLens daemon...", EditorStyles.boldLabel);
                return;
            }

            if (!_client.IsConnected)
            {
                EditorGUILayout.HelpBox("RunLens daemon not connected. Start with 'runlens daemon'.", MessageType.Warning);
                if (GUILayout.Button("Retry"))
                    _ = TryConnectAsync();
                return;
            }

            EditorGUILayout.BeginHorizontal();
            EditorGUILayout.LabelField("RunLens Session Manager", EditorStyles.boldLabel);

            if (_session.IsRecording)
            {
                if (GUILayout.Button("Stop Recording", GUILayout.Width(120)))
                    _ = StopRecordingAsync();
            }
            else
            {
                if (GUILayout.Button("Start Recording", GUILayout.Width(120)))
                    _ = StartRecordingAsync();
            }
            EditorGUILayout.EndHorizontal();

            EditorGUILayout.Space();

            if (_session.IsRecording)
            {
                EditorGUILayout.LabelField("Recording...", EditorStyles.miniLabel);
                EditorGUILayout.Space();
            }

            if (GUILayout.Button("Refresh"))
                _ = RefreshSessionsAsync();

            _scroll = EditorGUILayout.BeginScrollView(_scroll);
            foreach (var s in _sessions)
            {
                EditorGUILayout.BeginHorizontal();
                var id = s.session_id ?? "?";
                EditorGUILayout.LabelField(id.Length > 8 ? id[..8] : id);
                EditorGUILayout.LabelField($"{s.source_event_count} events");
                EditorGUILayout.EndHorizontal();
            }
            EditorGUILayout.EndScrollView();
        }

        async Task StartRecordingAsync()
        {
            await _session.StartRecordingAsync($"unity-editor:{Application.productName}");
            Repaint();
        }

        async Task StopRecordingAsync()
        {
            await _session.StopRecordingAsync();
            await RefreshSessionsAsync();
        }

        void OnDisable()
        {
            _client?.Disconnect();
        }
    }
}
