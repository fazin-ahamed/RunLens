using System;
using System.Threading.Tasks;

namespace RunLens
{
    public class RunLensSession
    {
        private RunLensClient _client;

        public string ActiveSessionId { get; private set; }
        public bool IsRecording => ActiveSessionId != null;

        public RunLensSession(RunLensClient client)
        {
            _client = client;
        }

        public async Task<RunLensSessionInfo[]> ListSessionsAsync(int limit = 20)
        {
            var result = await _client.CallAsync<RunLensSessionInfo[]>("session.list",
                new SessionListParams { limit = limit });
            return result ?? Array.Empty<RunLensSessionInfo>();
        }

        public async Task<string> StartRecordingAsync(string label = null)
        {
            var result = await _client.CallAsync<StartResult>("record.start",
                new RecordStartParams {
                    labels = string.IsNullOrEmpty(label) ? Array.Empty<string>() : new[] { label }
                });
            ActiveSessionId = result.session_id;
            return ActiveSessionId;
        }

        public async Task StopRecordingAsync()
        {
            if (!IsRecording) return;
            await _client.CallAsync("record.stop");
            ActiveSessionId = null;
        }

    }

    [Serializable]
    internal class StartResult
    {
        public string session_id;
    }

    [Serializable]
    internal class SessionListParams
    {
        public int limit;
    }

    [Serializable]
    internal class RecordStartParams
    {
        public string[] labels;
    }

    [Serializable]
    public class RunLensSessionInfo
    {
        public string session_id;
        public string project_id;
        public string state;
        public string started_at;
        public string stopped_at;
        public string command;
        public string[] args;
        public string[] labels;
        public long source_event_count;
        public bool imported;
        public string bundle_origin;
    }
}
