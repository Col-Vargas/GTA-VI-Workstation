using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace ViceWorkstationSetup
{
    internal static class Program
    {
        [STAThread]
        private static void Main()
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new InstallerForm());
        }
    }

    internal sealed class InstallerForm : Form
    {
        private readonly Color BgDeep = Color.FromArgb(9, 11, 18);
        private readonly Color BgPanel = Color.FromArgb(14, 18, 30);
        private readonly Color BgCard = Color.FromArgb(20, 26, 43);
        private readonly Color AccentCyan = Color.FromArgb(34, 211, 238);
        private readonly Color AccentPink = Color.FromArgb(244, 63, 142);
        private readonly Color AccentGold = Color.FromArgb(250, 204, 21);
        private readonly Color TextPrimary = Color.FromArgb(236, 241, 250);
        private readonly Color TextMuted = Color.FromArgb(138, 154, 184);

        private readonly TextBox _pathBox;
        private readonly CheckBox _chkDesktop;
        private readonly CheckBox _chkStartMenu;
        private readonly CheckBox _chkLaunch;
        private readonly ProgressBar _progress;
        private readonly Label _statusLabel;
        private readonly Button _installBtn;
        private readonly Button _browseBtn;
        private bool _installed;

        public InstallerForm()
        {
            Text = "Vice Workstation — Setup Wizard";
            ClientSize = new Size(560, 410);
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = BgDeep;
            ForeColor = TextPrimary;
            Font = new Font("Segoe UI", 9.5f);

            var asm = Assembly.GetExecutingAssembly();
            using (var iconStream = asm.GetManifestResourceStream("logo.ico"))
            {
                if (iconStream != null) Icon = new Icon(iconStream);
            }

            // Header Panel
            var header = new Panel { Dock = DockStyle.Top, Height = 86, BackColor = BgPanel };
            header.Paint += (s, e) =>
            {
                using (var br = new LinearGradientBrush(
                    new Point(0, header.Height - 3),
                    new Point(header.Width, header.Height - 3),
                    AccentCyan, AccentPink))
                {
                    e.Graphics.FillRectangle(br, 0, header.Height - 3, header.Width, 3);
                }
            };

            var pic = new PictureBox
            {
                Location = new Point(22, 16),
                Size = new Size(52, 52),
                SizeMode = PictureBoxSizeMode.Zoom,
                BackColor = Color.Transparent
            };
            using (var logoStream = asm.GetManifestResourceStream("logo.png"))
            {
                if (logoStream != null) pic.Image = Image.FromStream(logoStream);
            }
            header.Controls.Add(pic);

            var title = new Label
            {
                Text = "VICE WORKSTATION",
                Font = new Font("Segoe UI", 16f, FontStyle.Bold),
                ForeColor = AccentCyan,
                Location = new Point(88, 16),
                AutoSize = true
            };
            var sub = new Label
            {
                Text = "GTA VI  ·  R A G E  9  Asset Studio & Modding Suite  (v1.0.0)",
                Font = new Font("Segoe UI", 9.5f),
                ForeColor = TextMuted,
                Location = new Point(90, 48),
                AutoSize = true
            };
            header.Controls.Add(title);
            header.Controls.Add(sub);
            Controls.Add(header);

            // Install Path Card
            var lblDir = new Label
            {
                Text = "Installation Folder",
                Font = new Font("Segoe UI", 9.5f, FontStyle.Bold),
                ForeColor = TextPrimary,
                Location = new Point(26, 108),
                AutoSize = true
            };
            Controls.Add(lblDir);

            string defaultDir = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "ViceWorkstation");

            _pathBox = new TextBox
            {
                Text = defaultDir,
                Location = new Point(26, 134),
                Size = new Size(412, 26),
                BackColor = BgCard,
                ForeColor = TextPrimary,
                BorderStyle = BorderStyle.FixedSingle
            };
            Controls.Add(_pathBox);

            _browseBtn = new Button
            {
                Text = "Browse…",
                Location = new Point(446, 132),
                Size = new Size(88, 28),
                FlatStyle = FlatStyle.Flat,
                BackColor = BgCard,
                ForeColor = TextPrimary
            };
            _browseBtn.FlatAppearance.BorderColor = Color.FromArgb(45, 58, 90);
            _browseBtn.Click += (s, e) =>
            {
                using (var dlg = new FolderBrowserDialog { SelectedPath = _pathBox.Text })
                {
                    if (dlg.ShowDialog() == DialogResult.OK)
                        _pathBox.Text = Path.Combine(dlg.SelectedPath, "ViceWorkstation");
                }
            };
            Controls.Add(_browseBtn);

            // Options
            _chkDesktop = new CheckBox
            {
                Text = "Create Desktop shortcut",
                Checked = true,
                Location = new Point(28, 178),
                AutoSize = true,
                ForeColor = TextPrimary
            };
            _chkStartMenu = new CheckBox
            {
                Text = "Create Start Menu shortcut",
                Checked = true,
                Location = new Point(28, 206),
                AutoSize = true,
                ForeColor = TextPrimary
            };
            _chkLaunch = new CheckBox
            {
                Text = "Launch Vice Workstation after installation",
                Checked = true,
                Location = new Point(28, 234),
                AutoSize = true,
                ForeColor = AccentCyan
            };
            Controls.Add(_chkDesktop);
            Controls.Add(_chkStartMenu);
            Controls.Add(_chkLaunch);

            // Progress & Gold Status
            _progress = new ProgressBar
            {
                Location = new Point(26, 282),
                Size = new Size(508, 16),
                Style = ProgressBarStyle.Continuous,
                Minimum = 0,
                Maximum = 100
            };
            Controls.Add(_progress);

            _statusLabel = new Label
            {
                Text = "Ready to install Vice Workstation.",
                ForeColor = AccentGold,
                Location = new Point(26, 306),
                Size = new Size(508, 22)
            };
            Controls.Add(_statusLabel);

            // Bottom Action Bar
            var cancelBtn = new Button
            {
                Text = "Close",
                Location = new Point(340, 354),
                Size = new Size(90, 34),
                FlatStyle = FlatStyle.Flat,
                BackColor = BgCard,
                ForeColor = TextMuted
            };
            cancelBtn.FlatAppearance.BorderColor = Color.FromArgb(45, 58, 90);
            cancelBtn.Click += (s, e) => Close();
            Controls.Add(cancelBtn);

            _installBtn = new Button
            {
                Text = "Install",
                Location = new Point(440, 354),
                Size = new Size(94, 34),
                FlatStyle = FlatStyle.Flat,
                BackColor = AccentCyan,
                ForeColor = BgDeep,
                Font = new Font("Segoe UI", 9.5f, FontStyle.Bold)
            };
            _installBtn.FlatAppearance.BorderSize = 0;
            _installBtn.Click += OnInstallClick;
            Controls.Add(_installBtn);
        }

        private async void OnInstallClick(object sender, EventArgs e)
        {
            if (_installed)
            {
                if (_chkLaunch.Checked)
                {
                    string exe = Path.Combine(_pathBox.Text.Trim(), "ViceWorkstation.exe");
                    if (File.Exists(exe)) Process.Start(new ProcessStartInfo(exe) { UseShellExecute = true });
                }
                Close();
                return;
            }

            string targetDir = _pathBox.Text.Trim();
            if (string.IsNullOrWhiteSpace(targetDir)) return;

            _installBtn.Enabled = false;
            _browseBtn.Enabled = false;
            _pathBox.Enabled = false;
            _statusLabel.Text = "Installing Vice Workstation…";
            _progress.Value = 15;

            try
            {
                await Task.Run(() =>
                {
                    Directory.CreateDirectory(targetDir);
                    var asm = Assembly.GetExecutingAssembly();
                    ExtractResource(asm, "ViceWorkstation.exe", Path.Combine(targetDir, "ViceWorkstation.exe"));
                    ExtractResource(asm, "THIRD_PARTY_NOTICES.txt", Path.Combine(targetDir, "THIRD_PARTY_NOTICES.txt"));
                });
                _progress.Value = 75;
                _statusLabel.Text = "Creating shortcuts…";

                string exePath = Path.Combine(targetDir, "ViceWorkstation.exe");
                if (_chkDesktop.Checked)
                {
                    string desktop = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
                    CreateShortcut(Path.Combine(desktop, "Vice Workstation.lnk"), exePath, targetDir);
                }
                if (_chkStartMenu.Checked)
                {
                    string startMenu = Path.Combine(
                        Environment.GetFolderPath(Environment.SpecialFolder.Programs),
                        "Vice Workstation");
                    Directory.CreateDirectory(startMenu);
                    CreateShortcut(Path.Combine(startMenu, "Vice Workstation.lnk"), exePath, targetDir);
                }

                _progress.Value = 100;
                _statusLabel.Text = "Installation complete! Click Finish to launch.";
                _installed = true;
                _installBtn.Text = "Finish";
                _installBtn.BackColor = Color.FromArgb(52, 211, 153);
                _installBtn.Enabled = true;
            }
            catch (Exception ex)
            {
                _statusLabel.Text = "Installation failed: " + ex.Message;
                _installBtn.Enabled = true;
                _browseBtn.Enabled = true;
                _pathBox.Enabled = true;
            }
        }

        private static void ExtractResource(Assembly asm, string resName, string destPath)
        {
            using (var src = asm.GetManifestResourceStream(resName))
            {
                if (src == null) return;
                using (var dst = File.Create(destPath))
                {
                    src.CopyTo(dst);
                }
            }
        }

        private static void CreateShortcut(string lnkPath, string targetPath, string workingDir)
        {
            Type shellType = Type.GetTypeFromProgID("WScript.Shell");
            if (shellType == null) return;
            dynamic shell = Activator.CreateInstance(shellType);
            dynamic shortcut = shell.CreateShortcut(lnkPath);
            shortcut.TargetPath = targetPath;
            shortcut.WorkingDirectory = workingDir;
            shortcut.IconLocation = targetPath + ",0";
            shortcut.Description = "Vice Workstation — GTA VI / RAGE 9 Asset Studio";
            shortcut.Save();
            Marshal.FinalReleaseComObject(shortcut);
            Marshal.FinalReleaseComObject(shell);
        }
    }
}
