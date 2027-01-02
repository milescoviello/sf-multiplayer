using System.IO;
using UnityEngine;
using UnityEngine.PostProcessing;

namespace PictureRecorder
{
    // A camera that is told to draw once more after the end of a frame shows another picture: the engine keeps 16-bit
    // floats between the cameras of a frame, and animations that wait for the end of the frame have moved on.
    public sealed class Exposure
    {
        private readonly Camera[] _cameras;
        private readonly RenderTexture _target = new RenderTexture(Shot.Width, Shot.Height, 24, RenderTextureFormat.ARGB32);
        private readonly int? _seed;
        private readonly bool _keepsParticles;
        private Random.State _random;
        private Camera _window;

        public Exposure(int? seed, bool keepsParticles, params Camera[] cameras)
        {
            _seed = seed;
            _keepsParticles = keepsParticles;
            _cameras = cameras;
            foreach (Camera view in cameras)
            {
                view.targetTexture = _target;
                view.aspect = (float)Shot.Width / Shot.Height;
                var effects = view.GetComponent<PostProcessingBehaviour>();
                effects.enabled = false;
                effects.enabled = true;
            }
            Camera.onPreCull += Begin;
        }

        private void Begin(Camera view)
        {
            if (view != _cameras[0]) return;
            Camera.onPreCull -= Begin;
            view.orthographicSize = Shot.HalfHeight;
            // Particles have random numbers of their own.
            if (!_keepsParticles) foreach (ParticleSystem particles in Object.FindObjectsOfType<ParticleSystem>()) particles.Clear(false);
            _random = Random.state;
            if (_seed.HasValue) Random.InitState(_seed.Value);
        }

        // The engine lays overlays over the window alone, after the last camera.
        public void ShowInTheWindow()
        {
            _window = new GameObject("Window").AddComponent<Camera>();
            _window.depth = _cameras[_cameras.Length - 1].depth + 1;
            _window.cullingMask = 0;
            _window.clearFlags = CameraClearFlags.Nothing;
            _window.gameObject.AddComponent<Shown>().Picture = _target;
        }

        public void Save(string path)
        {
            if (_seed.HasValue) Random.state = _random;
            foreach (Camera view in _cameras) view.targetTexture = null;
            File.WriteAllBytes(path, Shot.Read(_window ? null : _target, TextureFormat.RGB24).EncodeToPNG());
            if (_window) Object.Destroy(_window.gameObject);
            Object.Destroy(_target);
        }

        private sealed class Shown : MonoBehaviour
        {
            public RenderTexture Picture;

            private void OnRenderImage(RenderTexture seen, RenderTexture target)
            {
                Graphics.Blit(Picture, target);
            }
        }
    }
}
