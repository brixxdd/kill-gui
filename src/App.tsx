import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

interface PortInfo {
  port: number;
  pid: number;
  process_name: string;
  address: string;
  state: string;
}

function App() {
  const [ports, setPorts] = useState<PortInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const [killing, setKilling] = useState<number | null>(null);

  useEffect(() => {
    loadPorts();
    const interval = setInterval(loadPorts, 3000);
    return () => clearInterval(interval);
  }, []);

  const loadPorts = async () => {
    try {
      const result = await invoke<PortInfo[]>("get_ports");
      setPorts(result);
      setLoading(false);
    } catch (e) {
      console.error("Error:", e);
      setLoading(false);
    }
  };

  const handleKill = async (port: PortInfo) => {
    if (port.pid === 0) {
      alert("No PID available for this port");
      return;
    }
    setKilling(port.port);
    try {
      await invoke("kill_port", { pid: port.pid });
      setTimeout(loadPorts, 500);
    } catch (e) {
      alert(`Error killing process: ${e}`);
    } finally {
      setKilling(null);
    }
  };

  return (
    <div className="container">
      <header data-tauri-drag-region>
        <h1 data-tauri-drag-region>Port Kill</h1>
        <p data-tauri-drag-region>Monitor and manage your development ports</p>
      </header>

      {loading ? (
        <div className="loading">Loading ports...</div>
      ) : (
        <>
          <div className="port-count">{ports.length} ports active</div>
          <div className="port-list">
            {ports.length === 0 ? (
              <div className="empty">
                <span className="empty-icon">🎉</span>
                <p>No dev ports in use</p>
                <p className="empty-hint">Start a dev server to see it here</p>
              </div>
            ) : (
              ports.map((p) => (
                <div key={p.port} className="port-card">
                  <div className="port-number">{p.port}</div>
                  <div className="port-info">
                    <span className="process-name">{p.process_name}</span>
                    <span className="pid">{p.pid > 0 ? `PID: ${p.pid}` : "PID: -"}</span>
                  </div>
                  <button
                    className={`kill-btn ${killing === p.port ? "killing" : ""}`}
                    onClick={() => handleKill(p)}
                    disabled={killing === p.port || p.pid === 0}
                  >
                    {killing === p.port ? "Killing..." : "Kill"}
                  </button>
                </div>
              ))
            )}
          </div>
        </>
      )}
    </div>
  );
}

export default App;