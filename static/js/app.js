(() => {
  const state = {
    user: null,
    pets: [],
    selectedFile: null,
  };

  // Elements
  const authView = document.getElementById("auth-view");
  const dashboardView = document.getElementById("dashboard-view");
  const userNav = document.getElementById("user-nav");
  const userInitials = document.getElementById("user-initials");
  const userNameDisplay = document.getElementById("user-name-display");
  const userEmailDisplay = document.getElementById("user-email-display");
  const welcomeName = document.getElementById("welcome-name");
  const petCount = document.getElementById("pet-count");

  const tabLogin = document.getElementById("tab-login");
  const tabRegister = document.getElementById("tab-register");
  const tabIndicator = document.getElementById("tab-indicator");
  const loginForm = document.getElementById("login-form");
  const registerForm = document.getElementById("register-form");
  const loginSubmit = document.getElementById("login-submit");
  const registerSubmit = document.getElementById("register-submit");
  const logoutBtn = document.getElementById("logout-btn");

  const petForm = document.getElementById("pet-form");
  const petSubmit = document.getElementById("pet-submit");
  const petsGrid = document.getElementById("pets-grid");
  const petsEmpty = document.getElementById("pets-empty");

  const dropzone = document.getElementById("photo-dropzone");
  const photoInput = document.getElementById("pet-photo");
  const dropzonePlaceholder = document.getElementById("dropzone-placeholder");
  const photoPreviewWrap = document.getElementById("photo-preview-wrap");
  const photoPreview = document.getElementById("photo-preview");
  const removePhotoBtn = document.getElementById("remove-photo-btn");

  const phoneInput = document.getElementById("reg-phone");
  const toastContainer = document.getElementById("toast-container");

  // Toast helper
  function showToast(message, type = "info") {
    const toast = document.createElement("div");
    toast.className = `toast ${type}`;
    toast.textContent = message;
    toastContainer.appendChild(toast);
    setTimeout(() => {
      toast.classList.add("leaving");
      setTimeout(() => toast.remove(), 300);
    }, 3400);
  }

  function setLoading(button, isLoading) {
    button.classList.toggle("loading", isLoading);
    button.disabled = isLoading;
  }

  function shakeElement(el) {
    el.classList.remove("shake");
    void el.offsetWidth;
    el.classList.add("shake");
  }

  // Máscara simples de telefone brasileiro
  phoneInput.addEventListener("input", (e) => {
    const digits = e.target.value.replace(/\D/g, "").slice(0, 11);
    let formatted = digits;
    if (digits.length > 6) {
      formatted =
        digits.length === 11
          ? `(${digits.slice(0, 2)}) ${digits.slice(2, 7)}-${digits.slice(7)}`
          : `(${digits.slice(0, 2)}) ${digits.slice(2, 6)}-${digits.slice(6)}`;
    } else if (digits.length > 2) {
      formatted = `(${digits.slice(0, 2)}) ${digits.slice(2)}`;
    }
    e.target.value = formatted;
  });

  // Alternância de abas Login <-> Criar Conta
  function switchTab(tab) {
    const isRegister = tab === "register";
    tabLogin.classList.toggle("active", !isRegister);
    tabRegister.classList.toggle("active", isRegister);
    tabLogin.setAttribute("aria-selected", String(!isRegister));
    tabRegister.setAttribute("aria-selected", String(isRegister));
    tabIndicator.classList.toggle("register-active", isRegister);
    loginForm.classList.toggle("active", !isRegister);
    registerForm.classList.toggle("active", isRegister);
  }

  tabLogin.addEventListener("click", () => switchTab("login"));
  tabRegister.addEventListener("click", () => switchTab("register"));

  // Transição entre Views
  function showAuthView() {
    state.user = null;
    state.pets = [];
    dashboardView.classList.add("hidden");
    userNav.classList.add("hidden");
    authView.classList.remove("hidden");
  }

  function showDashboardView(user) {
    state.user = user;
    const firstName = user.full_name.trim().split(/\s+/)[0] || "Tutor";
    const initials = user.full_name
      .trim()
      .split(/\s+/)
      .slice(0, 2)
      .map((p) => p[0]?.toUpperCase() || "")
      .join("");

    userInitials.textContent = initials || "VT";
    userNameDisplay.textContent = user.full_name;
    userEmailDisplay.textContent = user.email;
    welcomeName.textContent = firstName;

    authView.classList.add("hidden");
    userNav.classList.remove("hidden");
    dashboardView.classList.remove("hidden");
  }

  // Renderização dos Pets
  const SIZE_LABELS = {
    pequeno: "Porte Pequeno",
    medio: "Porte Médio",
    grande: "Porte Grande",
  };

  function formatWeight(kg) {
    return `${Number(kg).toLocaleString("pt-BR", {
      minimumFractionDigits: 0,
      maximumFractionDigits: 2,
    })} kg`;
  }

  function createPetCard(pet, index = 0) {
    const card = document.createElement("article");
    card.className = "pet-card";
    card.style.animationDelay = `${Math.min(index * 65, 360)}ms`;

    const isCat = pet.species === "cat";
    const speciesLabel = isCat ? "🐱 Gato" : "🐶 Cachorro";
    const fallbackEmoji = isCat ? "🐱" : "🐶";

    const media = document.createElement("div");
    media.className = "pet-media";

    if (pet.photo_url) {
      const img = document.createElement("img");
      img.src = pet.photo_url;
      img.alt = `Foto de ${pet.name}`;
      img.loading = "lazy";
      media.appendChild(img);
    } else {
      const avatar = document.createElement("div");
      avatar.className = "pet-fallback-avatar";
      avatar.textContent = fallbackEmoji;
      media.appendChild(avatar);
    }

    const chip = document.createElement("span");
    chip.className = "species-chip";
    chip.textContent = speciesLabel;
    media.appendChild(chip);

    const body = document.createElement("div");
    body.className = "pet-body";

    const title = document.createElement("h4");
    title.textContent = pet.name;

    const meta = document.createElement("div");
    meta.className = "pet-meta";

    const sizeTag = document.createElement("span");
    sizeTag.className = "meta-tag";
    sizeTag.textContent = SIZE_LABELS[pet.size] || pet.size;

    const weightTag = document.createElement("span");
    weightTag.className = "meta-tag weight";
    weightTag.textContent = formatWeight(pet.weight_kg);

    meta.append(sizeTag, weightTag);
    body.append(title, meta);
    card.append(media, body);
    return card;
  }

  function renderPets() {
    petCount.textContent = String(state.pets.length);
    petsGrid.innerHTML = "";

    if (state.pets.length === 0) {
      petsEmpty.classList.remove("hidden");
      return;
    }

    petsEmpty.classList.add("hidden");
    state.pets.forEach((pet, i) => {
      petsGrid.appendChild(createPetCard(pet, i));
    });
  }

  async function loadPets() {
    const res = await fetch("/api/pets");
    if (res.status === 401) {
      showAuthView();
      return;
    }
    const data = await res.json();
    if (!res.ok) {
      showToast(data.error || "Erro ao carregar animais.", "error");
      return;
    }
    state.pets = data.pets || [];
    renderPets();
  }

  // API Auth: Login
  loginForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    const email = loginForm.email.value.trim();
    const password = loginForm.password.value;

    if (!email || !password) {
      shakeElement(loginForm);
      showToast("Preencha e-mail e senha para entrar.", "error");
      return;
    }

    setLoading(loginSubmit, true);
    try {
      const res = await fetch("/api/auth/login", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email, password }),
      });
      const data = await res.json();
      if (!res.ok) {
        shakeElement(loginForm);
        showToast(data.error || "Não foi possível fazer login.", "error");
        return;
      }
      loginForm.reset();
      showDashboardView(data.user);
      await loadPets();
      showToast(`Bem-vindo(a), ${data.user.full_name.split(" ")[0]}!`, "success");
    } catch {
      showToast("Erro de conexão com o servidor.", "error");
    } finally {
      setLoading(loginSubmit, false);
    }
  });

  // API Auth: Register
  registerForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    const full_name = registerForm.full_name.value.trim();
    const email = registerForm.email.value.trim();
    const phone = registerForm.phone.value.trim();
    const password = registerForm.password.value;

    if (!full_name || !email || !phone || !password) {
      shakeElement(registerForm);
      showToast("Preencha todos os campos obrigatórios (*).", "error");
      return;
    }

    setLoading(registerSubmit, true);
    try {
      const res = await fetch("/api/auth/register", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ full_name, email, phone, password }),
      });
      const data = await res.json();
      if (!res.ok) {
        shakeElement(registerForm);
        showToast(data.error || "Não foi possível criar a conta.", "error");
        return;
      }
      registerForm.reset();
      showDashboardView(data.user);
      await loadPets();
      showToast("Conta criada com sucesso! Agora cadastre seus pets.", "success");
    } catch {
      showToast("Erro de conexão com o servidor.", "error");
    } finally {
      setLoading(registerSubmit, false);
    }
  });

  // Logout
  logoutBtn.addEventListener("click", async () => {
    try {
      await fetch("/api/auth/logout", { method: "POST" });
    } finally {
      showAuthView();
      switchTab("login");
      showToast("Você saiu da sua conta.");
    }
  });

  // Photo Dropzone
  function clearPhoto() {
    state.selectedFile = null;
    photoInput.value = "";
    photoPreview.src = "";
    photoPreviewWrap.classList.add("hidden");
    dropzonePlaceholder.classList.remove("hidden");
  }

  function handlePhotoFile(file) {
    if (!file) return;
    if (!file.type.startsWith("image/")) {
      showToast("Selecione um arquivo de imagem (JPG, PNG ou WEBP).", "error");
      return;
    }
    if (file.size > 5 * 1024 * 1024) {
      showToast("A foto deve ter no máximo 5 MB.", "error");
      return;
    }
    state.selectedFile = file;
    const reader = new FileReader();
    reader.onload = () => {
      photoPreview.src = reader.result;
      dropzonePlaceholder.classList.add("hidden");
      photoPreviewWrap.classList.remove("hidden");
    };
    reader.readAsDataURL(file);
  }

  dropzone.addEventListener("click", (e) => {
    if (e.target === removePhotoBtn) return;
    photoInput.click();
  });

  dropzone.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      photoInput.click();
    }
  });

  photoInput.addEventListener("change", () => {
    if (photoInput.files[0]) handlePhotoFile(photoInput.files[0]);
  });

  dropzone.addEventListener("dragover", (e) => {
    e.preventDefault();
    dropzone.classList.add("dragover");
  });

  dropzone.addEventListener("dragleave", () => {
    dropzone.classList.remove("dragover");
  });

  dropzone.addEventListener("drop", (e) => {
    e.preventDefault();
    dropzone.classList.remove("dragover");
    if (e.dataTransfer.files[0]) handlePhotoFile(e.dataTransfer.files[0]);
  });

  removePhotoBtn.addEventListener("click", (e) => {
    e.stopPropagation();
    clearPhoto();
  });

  // Cadastro de Animal
  petForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    const species = petForm.querySelector('input[name="species"]:checked')?.value;
    const name = petForm.name.value.trim();
    const size = petForm.querySelector('input[name="size"]:checked')?.value;
    const weight = petForm.weight_kg.value.trim();

    if (!species || !name || !size || !weight) {
      shakeElement(petForm);
      showToast("Preencha espécie, nome, tamanho e peso (*).", "error");
      return;
    }

    const formData = new FormData();
    formData.append("species", species);
    formData.append("name", name);
    formData.append("size", size);
    formData.append("weight_kg", weight);
    if (state.selectedFile) {
      formData.append("photo", state.selectedFile);
    }

    setLoading(petSubmit, true);
    try {
      const res = await fetch("/api/pets", {
        method: "POST",
        body: formData,
      });
      const data = await res.json();
      if (!res.ok) {
        shakeElement(petForm);
        showToast(data.error || "Não foi possível cadastrar o animal.", "error");
        return;
      }

      state.pets.unshift(data.pet);
      renderPets();
      petForm.reset();
      clearPhoto();
      showToast(`${data.pet.name} cadastrado(a) com sucesso!`, "success");
    } catch {
      showToast("Erro de conexão ao cadastrar animal.", "error");
    } finally {
      setLoading(petSubmit, false);
    }
  });

  // Bootstrap: verificar sessão ativa
  async function init() {
    try {
      const res = await fetch("/api/auth/me");
      if (res.ok) {
        const data = await res.json();
        showDashboardView(data.user);
        await loadPets();
        return;
      }
    } catch {
      // ignora erro inicial e mostra home
    }
    showAuthView();
  }

  init();
})();
